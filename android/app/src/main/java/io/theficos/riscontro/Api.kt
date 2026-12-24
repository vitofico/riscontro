package io.theficos.riscontro

import java.io.IOException
import java.net.URI
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.TimeUnit
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import okhttp3.*
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody

internal fun origin(input: String): String {
    val raw = input.trim()
    val uri = URI(raw)
    require(uri.scheme == "https" && uri.host != null && uri.userInfo == null &&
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
private val defaultHttp = OkHttpClient.Builder()
    .followRedirects(false).followSslRedirects(false)
    .retryOnConnectionFailure(false).callTimeout(25, TimeUnit.SECONDS).build()

internal class Api(
    private val host: String,
    private val session: Session? = null,
    private val http: Call.Factory = defaultHttp
) {
    init { require(origin(host) == host && (session == null || session.origin == host)) }

    private data class Reply(val first: String, val cookie: Cookie?, val tag: String?, val unchanged: Boolean = false)

    private fun send(path: String, payload: String? = null, put: Boolean = false, tag: String? = null): Reply {
        val request = Request.Builder().url(host + path)
        session?.let { request.header("Cookie", it.cookie).header("X-Riscontro-Session", it.id) }
        tag?.let { request.header("If-None-Match", it) }
        if (payload != null) {
            request.header("Origin", host)
            val body = payload.toRequestBody("application/json".toMediaType())
            if (put) request.put(body) else request.post(body)
        }
        http.newCall(request.build()).execute().use { response ->
            if (response.code == 304 && tag != null) return Reply("", null, tag, true)
            val source = response.body?.source()
            if (source?.request(12L * 1024 * 1024 + 1) == true) throw IOException()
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
    }

    private fun signIn(path: String, values: Map<String, String>): Session {
        val (text, cookie) = send(path, json.encodeToString(values))
        val user = json.parseToJsonElement(text).jsonObject.getValue("user").jsonObject
        requireNotNull(cookie)
        require(cookie.expiresAt > System.currentTimeMillis() && cookie.value.isNotBlank())
        return Session(host, cookie.name + "=" + cookie.value, user.getValue("session").jsonPrimitive.content,
            user.getValue("name").jsonPrimitive.content, cookie.expiresAt)
    }

    fun login(name: String, password: String) =
        signIn("/auth/login", mapOf("username" to name, "password" to password))
    fun exchange(code: String, verifier: String) =
        signIn("/auth/mobile/exchange", mapOf("code" to code, "verifier" to verifier))
    fun logout() { send("/auth/logout", "{}") }
    fun profile(): Revision = json.decodeFromString(send("/api/v1/me/profile").first)
    fun save(update: Revision): Revision =
        json.decodeFromString(send("/api/v1/me/profile", json.encodeToString(update), true).first)
    fun edition(language: String, snapshot: Snapshot): Pair<Edition, String?> {
        require(language in languages)
        val cached = snapshot.edition?.takeIf { snapshot.editionLanguage == language && snapshot.session == session }
        val response = send("/api/v1/edition?lang=$language", tag = cached?.let { snapshot.editionTag })
        val value = if (response.unchanged) requireNotNull(cached) else json.decodeFromString<Edition>(response.first)
        return value to response.tag
    }
    fun budget(limit: Int, automatic: Int): Budget {
        require(limit in 0..1000 && automatic in 0..100)
        val body = json.encodeToString(mapOf("limit" to limit, "automatic" to automatic))
        return json.decodeFromString(send("/api/v1/me/budget", body, true).first)
    }
    fun sources(muted: List<String>) {
        send("/api/v1/me/sources", json.encodeToString(mapOf("muted" to muted)), true)
    }
    fun askAcross(language: String, question: String, token: String): Across {
        require(language in languages && question.isNotBlank())
        val payload = buildJsonObject {
            put("question", question)
            put("lang", language)
            if (token.isNotBlank()) put("token", token)
        }
        return json.decodeFromString(send("/api/v1/ask", payload.toString()).first)
    }
    fun generate(story: Story, language: String, question: String, token: String): Synthesis {
        require(Regex("[a-zA-Z0-9_-]+").matches(story.id))
        val action = if (question.isBlank()) "syntheses" else "ask"
        val payload = buildJsonObject {
            put("version", story.version)
            put("lang", language)
            if (question.isNotBlank()) put("question", question)
            if (token.isNotBlank()) put("token", token)
        }
        return json.decodeFromString(send("/api/v1/events/${story.id}/$action", payload.toString()).first)
    }
}
