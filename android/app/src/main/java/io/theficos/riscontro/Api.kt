package io.theficos.riscontro

import okio.buffer
import java.io.IOException
import java.net.URI
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.TimeUnit
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import okhttp3.*
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody

// Older servers return previews without a sufficiency decision. Their
// missing boolean must never authorize the second, paid step.
internal fun decodeResearch(body: String): Story? {
    val result = json.parseToJsonElement(body)
    if (result == JsonNull) return null
    return json.decodeFromJsonElement<Story>(result).copy(
        researchChecked = result.jsonObject["insufficient"] == JsonPrimitive(false))
}

// Accept a pasted hostname in the welcome form. All network calls still
// require an explicit, validated HTTPS origin.
internal fun serverAddress(input: String): String? {
    val value = input.trim()
    if (value.isEmpty() || value.startsWith("/") || value.contains('\\')) return null
    val address = if ("://" in value) value else "https://$value"
    return runCatching { origin(address) }.getOrNull()
}

internal fun origin(input: String): String {
    val raw = input.trim()
    val uri = URI(raw)
    require(uri.scheme.equals("https", ignoreCase = true) && uri.host != null && uri.userInfo == null &&
        uri.query == null && uri.fragment == null && uri.rawPath in listOf("", "/"))
    return raw.toHttpUrl().toString().removeSuffix("/")
}

private fun ByteArray.hex() = joinToString("") { "%02x".format(it.toInt() and 255) }
internal fun verifier() = ByteArray(32).also { SecureRandom().nextBytes(it) }.hex()
internal fun Pending.url(): String {
    val challenge = MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray()).hex()
    return "$origin/auth/login/oidc?mobile_challenge=$challenge"
}

internal class Failure(val status: Int, val code: String?) : IOException()
// The request may have reached the model, so it can count even without a reply.
internal class InferenceTimeout : IOException()
internal class ResponseTooLarge(val limit: Long) : IOException()
internal const val EDITION_BYTES = 12L * 1024 * 1024
internal val defaultHttp = OkHttpClient.Builder()
    .followRedirects(false).followSslRedirects(false)
    .retryOnConnectionFailure(false).callTimeout(25, TimeUnit.SECONDS).build()

// The model adapter may wait up to 60 s without returning response bytes.
// Extend both deadlines only for generation. Never retry a paid submission.
internal val inferenceHttp = defaultHttp.newBuilder()
    .readTimeout(70, TimeUnit.SECONDS).callTimeout(75, TimeUnit.SECONDS).build()

// A slow link may need minutes for a full edition. The default connect and read
// timeouts still end a stalled transfer. Stay finite: a sync holds the reader lock.
internal val editionHttp = defaultHttp.newBuilder().callTimeout(3, TimeUnit.MINUTES).build()

internal val conditionalCount = java.util.concurrent.atomic.AtomicLong()
internal val recoveryCount = java.util.concurrent.atomic.AtomicLong()

internal class Api(
    private val host: String,
    private val session: Session? = null,
    private val http: Call.Factory = defaultHttp,
    private val progress: (Int) -> Unit = {},
    private val active: (Call?) -> Unit = {}
) {
    init { require(origin(host) == host && (session == null || session.origin == host)) }

    private class Reply(val first: String, val cookie: Cookie?, val tag: String?, val unchanged: Boolean = false, val edition: Edition? = null)

    @OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
    internal fun streamEdition(body: ResponseBody, call: Call? = null, size: Long? = null): Edition {
        val total = size ?: body.contentLength()
        var received = 0L
        var last = -2
        val stream = object : okio.ForwardingSource(body.source()) {
            override fun read(sink: okio.Buffer, byteCount: Long): Long {
                val count = super.read(sink, minOf(byteCount, EDITION_BYTES - received + 1))
                if (count > 0) {
                    received += count
                    if (received > EDITION_BYTES) throw ResponseTooLarge(EDITION_BYTES)
                    val percent = if (total > 0) minOf(100L, 100L * received / total).toInt() else -1
                    if (percent != last) progress(percent)
                    if (call?.isCanceled() == true) throw kotlinx.coroutines.CancellationException("Edition cancelled")
                    last = percent
                }
                return count
            }
        }.buffer()
        return stream.use { json.decodeFromStream<Edition>(it.inputStream()) }
    }

    private fun send(path: String, payload: String? = null, put: Boolean = false, tag: String? = null, inference: Boolean = false): Reply {
        val request = Request.Builder().url(host + path)
        session?.let { request.header("Cookie", it.cookie).header("X-Riscontro-Session", it.id) }
        tag?.let { request.header("If-None-Match", it) }
        if (payload != null) {
            request.header("Origin", host)
            val body = payload.toRequestBody("application/json".toMediaType())
            if (put) request.put(body) else request.post(body)
        }
        val editionRequest = path.startsWith("/api/v1/edition?")
        val transport = when {
            http !== defaultHttp -> http
            inference -> inferenceHttp
            editionRequest -> editionHttp
            else -> http
        }
        if (editionRequest) request.header("X-Riscontro-Delta", "1")
        val call = transport.newCall(request.build())
        if (editionRequest && tag != null) conditionalCount.incrementAndGet()
        if (editionRequest) active(call)
        try {
        call.execute().use { response ->
            if (response.code == 304 && tag != null) {
                val returned = response.header("ETag")
                if (returned == null || returned == tag) return Reply("", null, tag, true)
                response.close()
                recoveryCount.incrementAndGet()
                return send(path)
            }
            val ceiling = when {
                !response.isSuccessful -> 64L * 1024
                path.startsWith("/api/v1/edition?") || inference -> EDITION_BYTES
                else -> 512L * 1024
            }
            if ((response.body?.contentLength() ?: -1L) > ceiling) throw ResponseTooLarge(ceiling)
            if (editionRequest && response.isSuccessful) {
                val tagValue = response.header("ETag")?.takeIf { it.length in 2..160 && it.all { c -> c.code in 32..126 } }
                return Reply("", null, tagValue, edition = streamEdition(
                    requireNotNull(response.body), call, response.header("X-Riscontro-Size")?.toLongOrNull()))
            }
            val source = response.body?.source()
            if (source?.request(ceiling + 1) == true) throw ResponseTooLarge(ceiling)
            val text = source?.readUtf8().orEmpty()
            if (!response.isSuccessful) {
                val code = runCatching { json.parseToJsonElement(text).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
                throw Failure(response.code, code)
            }
            val cookie = Cookie.parseAll(response.request.url, response.headers).singleOrNull {
                it.name == "__Host-riscontro-session" && it.secure && it.httpOnly && it.hostOnly && it.path == "/"
            }
            val etag = response.header("ETag")?.takeIf { it.length in 2..160 && it.all { c -> c.code in 32..126 } }
            return Reply(text, cookie, etag)
        }
        } catch (e: IOException) {
            // A call deadline cancels the call as well, but nobody asked to stop it.
            if (call.isCanceled() && e !is java.io.InterruptedIOException) throw kotlinx.coroutines.CancellationException("Edition cancelled")
            throw e
        } finally {
            if (editionRequest) active(null)
        }
    }

    @Serializable private class Login(val user: Identity)
    @Serializable private class Identity(val session: String, val name: String)

    private fun signIn(path: String, values: Map<String, String>): Session {
        val reply = send(path, json.encodeToString(values))
        val user = json.decodeFromString<Login>(reply.first).user
        require(user.session.isNotBlank())
        val cookie = requireNotNull(reply.cookie)
        require(cookie.expiresAt > System.currentTimeMillis() && cookie.value.isNotBlank())
        return Session(host, cookie.name + "=" + cookie.value, user.session,
            user.name, cookie.expiresAt)
    }

    fun login(name: String, password: String) =
        signIn("/auth/login", mapOf("username" to name, "password" to password))
    fun exchange(code: String, verifier: String) =
        signIn("/auth/mobile/exchange", mapOf("code" to code, "verifier" to verifier))
    fun logout() { send("/auth/logout", "{}") }
    fun profile(): Revision = json.decodeFromString(send("/api/v1/me/profile").first)
    fun save(update: Revision): Revision {
        val result = json.decodeFromString<Revision>(send("/api/v1/me/profile", json.encodeToString(update), true).first)
        require(result.revision == update.revision + 1 && result.profile != null && result.profile == update.profile)
        return result
    }
    fun edition(language: String, snapshot: Snapshot): Pair<Edition, String?> {
        require(language in languages)
        val cached = snapshot.edition?.takeIf { snapshot.editionLanguage == language && snapshot.session == session }
        val path = "/api/v1/edition?lang=$language"
        val base = cached?.let { snapshot.editionTag }
        val response = send(path, tag = base)
        if (response.unchanged) return requireNotNull(cached) to response.tag
        val received = requireNotNull(response.edition)
        if (received.delta == null) return received.validated() to response.tag
        return try {
            require(response.tag != null && response.tag != base)
            received.rebuild(requireNotNull(cached), requireNotNull(base)).validated() to response.tag
        } catch (e: IllegalArgumentException) {
            // Recover only a rejected patch. Never retry a stopped or truncated transfer here.
            if (base == null) throw e
            recoveryCount.incrementAndGet()
            val full = send(path)
            requireNotNull(full.edition).validated() to full.tag
        }
    }
    fun budget(limit: Int, automatic: Int): Budget {
        require(limit in 0..1000 && automatic in 0..100)
        val body = json.encodeToString(mapOf("limit" to limit, "automatic" to automatic))
        return json.decodeFromString(send("/api/v1/me/budget", body, true).first)
    }
    fun sources(muted: List<String>) {
        send("/api/v1/me/sources", json.encodeToString(mapOf("muted" to muted)), true)
    }
    fun saved(story: Story, language: String): Synthesis? {
        require(language in languages && Regex("[a-zA-Z0-9_-]+").matches(story.id))
        return json.decodeFromString<Synthesis?>(send("/api/v1/events/${story.id}/saved?lang=$language&version=${story.version}").first)
    }
    fun changes(story: Story, language: String, earlier: Cursor, token: String): Synthesis {
        require(language in languages && Regex("[a-zA-Z0-9_-]+").matches(story.id))
        val body = buildJsonObject {
            put("version", story.version)
            put("lang", language)
            put("ids", json.encodeToJsonElement(earlier.ids))
            if (token.isNotBlank()) put("token", token)
        }
        return json.decodeFromString(send("/api/v1/events/${story.id}/changes", body.toString(), inference = true).first)
    }
    fun askAcross(language: String, question: String, token: String, days: Int = 0): Across {
        require(language in languages && validQuestion(question))
        val payload = buildJsonObject {
            put("question", question)
            if (days > 0) put("history_days", days)
            put("lang", language)
            if (token.isNotBlank()) put("token", token)
        }
        return json.decodeFromString(send("/api/v1/ask", payload.toString(), inference = true).first)
    }
    fun research(language: String, terms: String, sourceLanguage: String, event: String? = null): Story? {
        val payload = buildJsonObject {
            put("lang", language)
            if (event != null) put("event", event)
            else {
                put("terms", terms)
                put("language", sourceLanguage)
            }
        }
        return decodeResearch(send("/api/v1/research", payload.toString()).first)
    }

    fun preview(id: java.util.UUID): ReadingProgress =
        json.decodeFromString(send("/api/v1/reading-preview/$id").first)

    fun generate(story: Story, language: String, question: String?, token: String, reading: JsonObject? = null,
        progressId: java.util.UUID? = null): Synthesis {
        require(Regex("[a-zA-Z0-9_-]+").matches(story.id))
        require(language in languages)
        require(question == null || validQuestion(question))
        val action = if (question == null) "syntheses" else "ask"
        val payload = buildJsonObject {
            put("version", story.version)
            put("lang", language)
            if (question != null) put("question", question)
            if (reading != null) put("reading", reading)
            if (progressId != null) put("progress", progressId.toString())
            if (token.isNotBlank()) put("token", token)
        }
        return json.decodeFromString(send("/api/v1/events/${story.id}/$action", payload.toString(), inference = true).first)
    }
}

internal fun validQuestion(text: String) = text.isNotBlank() && text.length <= 1000

private fun Edition.rebuild(cached: Edition, tag: String): Edition {
    val patch = requireNotNull(delta)
    require(patch.base == tag && patch.previous == cached.events.size && patch.order.size <= 12_000)
    val used = BooleanArray(patch.previous)
    val changed = events.iterator()
    val result = patch.order.map { index ->
        if (index == -1) {
            require(changed.hasNext())
            changed.next()
        } else {
            require(index in used.indices && !used[index])
            used[index] = true
            cached.events[index]
        }
    }
    require(!changed.hasNext())
    return copy(events = result, delta = null)
}

private fun Edition.validated(): Edition {
    require(delta == null)
    val ids = hashSetOf<String>()
    for (event in events) {
        require(event.id.isNotBlank() && ids.add(event.id))
        val sources = hashSetOf<String>()
        require(event.sources.all { it.id.isNotBlank() && sources.add(it.id) })
    }
    return this
}
