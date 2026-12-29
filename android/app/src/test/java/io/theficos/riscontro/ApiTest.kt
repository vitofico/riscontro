package io.theficos.riscontro

import okhttp3.*
import okhttp3.ResponseBody.Companion.toResponseBody
import okio.Buffer
import org.junit.Assert.*
import org.junit.Test

class ApiTest {
    @Test fun welcomeAcceptsHostsAndKeepsOriginValidation() {
        assertEquals("https://news.example.org",serverAddress(" news.example.org "))
        assertEquals("https://news.example.org:8443", serverAddress("https://news.example.org:8443/"))
        listOf("", "http://news.example.org", "user@example.org", "//example.org", "example.org/path",
            "example.org?a", "example.org#fragment", "https://reader:password@example.org").forEach {
            assertNull(serverAddress(it))
        }
    }

    @Test fun disjointClientChanges() {
        val content = javaClass.getResourceAsStream("/profile-merge.json")!!.bufferedReader().use { it.readText() }
        val cases = json.decodeFromString<Map<String,Profile>>(content)
        val change = Edit("saved","new",true)
        assertEquals(cases["mobile"], change.applyTo(cases.getValue("base")))
        val web = payload(Revision(2), cases.getValue("web"))
        assertEquals(cases["expected"], merge(web,listOf(change),"it"))
    }
    @Test fun unchangedDayPayloads() {
        val session = Session(host,cookie,"one","Reporter",Long.MAX_VALUE)
        val stories=List(250){ Story("id"+it,1,"News", "2026-03-07","News","IT",emptyList(),summary="x".repeat(512)) }
        val body=json.encodeToString(Edition.serializer(),Edition(stories,Budget(1,10,50)))
        var bytes=0L
        val client=api(session) {
            if(it.header("If-None-Match")==null){
                bytes+=body.toByteArray().size
                it.response(body,200,"ETag","\"v1\"")
            }else it.response("",304,"ETag","\"v1\"")
        }
        val (cached,tag)=client.edition("it",Snapshot())
        val snapshot=Snapshot(session=session,edition=cached,editionLanguage="it",editionTag=tag)
        val first=bytes
        repeat(24){assertSame(cached,client.edition("it",snapshot).first)}
        assertEquals(first,bytes)
        repeat(24){client.edition("it",Snapshot())}
        println("24 refreshes conditional_body_bytes=0 unconditional_body_bytes="+(bytes-first))
        assertEquals(first*25,bytes)
    }
    @Test fun deltaReusesOnlyUnchangedStoriesAndReplacesAllMetadata() {
        val session = Session(host,cookie,"one","Reporter",Long.MAX_VALUE)
        val stories = List(250) { Story("id"+it,1,"News", "2026-03-07","News","IT",emptyList(),summary="x".repeat(512)) }
        val old = Edition(stories, Budget(0, 0, 0))
        val snapshot = Snapshot(session, edition = old, editionLanguage = "it", editionTag = "\"old\"")
        val changed = listOf(stories[1].copy(summary = "Corrected"), stories[0].copy(id = "new"))
        val order = listOf(-1, -1) + (249 downTo 3)
        val patch = Edition(changed, Budget(1,10,50), delta = EditionDelta("\"old\"",250,order))
        val expected = patch.copy(events = changed + stories.drop(3).reversed(), delta = null)
        fun bytes(value: Edition) = json.encodeToString(Edition.serializer(),value)
        val client = api(session) {
            assertEquals("1", it.header("X-Riscontro-Delta"))
            assertEquals("\"old\"", it.header("If-None-Match"))
            it.response(bytes(patch),200,"ETag","\"next\"")
        }
        val (fresh,tag) = client.edition("it",snapshot)
        assertEquals(expected, fresh)
        assertSame(stories.last(), fresh.events[2])
        assertEquals("\"next\"", tag)
        assertTrue(bytes(patch).length * 20 < bytes(expected).length)
        println("Edition delta bytes="+bytes(patch).length+" full="+bytes(expected).length)
    }

    @Test fun rejectedPatchRecoversOnceAndInterruptedTransferKeepsBase() {
        val old = Edition(listOf(Story("a",1,"A","2026-03-07","News","IT",emptyList())),Budget(0,0,0))
        val snapshot = Snapshot(edition = old, editionTag = "old", editionLanguage = "it")
        val valid = EditionDelta("old", 1, listOf(0))
        for (invalid in listOf(valid.copy(base="wrong"), valid.copy(previous=2), valid.copy(order=listOf(0,0)),
            valid.copy(order=listOf(-2)), valid.copy(order=listOf(1)), valid.copy(order=listOf(-1)))) {
            var calls = 0
            val client = api {
                calls++
                if (calls == 1) it.response(json.encodeToString(Edition.serializer(),
                    old.copy(events=emptyList(),delta=invalid)),200,"ETag","next")
                else {
                    assertNull(it.header("If-None-Match"))
                    it.response(edition,200,"ETag","recovered")
                }
            }
            assertEquals("recovered",client.edition("it",snapshot).second)
            assertEquals(2,calls)
        }
        var attempts = 0
        assertThrows(IllegalArgumentException::class.java) {
            api { attempts++; it.response("""{"events":[],"delta":{""") }.edition("it",snapshot)
        }
        assertEquals(1,attempts)
        assertSame(old,snapshot.edition)
        assertEquals("old",snapshot.editionTag)
    }

    private val host = "https://news.example.org"
    private val cookie = "__Host-riscontro-session=fake"
    private val identity = """{"user":{"session":"one","name":"Reporter"}}"""
    private val edition = """{"events":[],"budget":{"limit":5,"spent":1,"automatic":50,"prepared":0}}"""

    private fun api(session: Session? = null, reply: (Request) -> Response) =
        Api(host, session, OkHttpClient.Builder().addInterceptor { reply(it.request()) }.build())

    private fun Request.response(text: String, code: Int = 200, vararg headers: String) =
        Response.Builder().request(this).protocol(Protocol.HTTP_1_1).code(code).message("fixture")
            .headers(Headers.headersOf(*headers)).body(text.toResponseBody()).build()

    @Test fun loginAndExchangeRequireSecureLiveCookies() {
        val client = api { request ->
            assertEquals(host, request.header("Origin"))
            assertNull(request.header("Cookie"))
            val body = Buffer().also { request.body!!.writeTo(it) }.readUtf8()
            when (request.url.encodedPath) {
                "/auth/login" -> assertEquals("""{"username":"reader","password":"fixture"}""", body)
                "/auth/mobile/exchange" -> assertEquals("""{"code":"abc","verifier":"proof"}""", body)
                else -> error("Unexpected endpoint")
            }
            request.response(identity, 200, "Set-Cookie", "$cookie; Path=/; Secure; HttpOnly; Max-Age=600")
        }
        val local = client.login("reader", "fixture")
        val mobile = client.exchange("abc", "proof")
        for (session in listOf(local, mobile)) {
            assertEquals("one", session.id)
            assertEquals(cookie, session.cookie)
            assertEquals(host, session.origin)
        }
        for (attributes in listOf("Secure", "HttpOnly", "Secure; HttpOnly; Max-Age=0",
            "Secure; HttpOnly; Domain=news.example.org")) {
            val invalid = api { it.response(identity, 200, "Set-Cookie", "$cookie; Path=/; $attributes") }
            assertThrows(IllegalArgumentException::class.java) { invalid.exchange("abc", "proof") }
        }
    }

    @Test fun onlyReuseEditionsInTheOriginalLanguageAndSession() {
        val session = Session(host, cookie, "one", "Reporter", Long.MAX_VALUE)
        val version = "\"it-one\""
        val client = api(session) {
            assertEquals(cookie, it.header("Cookie"))
            assertEquals("one", it.header("X-Riscontro-Session"))
            if (it.header("If-None-Match") == null) it.response(edition, 200, "ETag", version)
            else {
                assertEquals(version, it.header("If-None-Match"))
                assertEquals("it", it.url.queryParameter("lang"))
                it.response("", 304)
            }
        }
        val (cached, tag) = client.edition("it", Snapshot())
        assertEquals(version, tag)
        val snapshot = Snapshot(session = session, edition = cached, editionLanguage = "it", editionTag = tag)
        assertSame(cached, client.edition("it", snapshot).first)
        assertNotSame(cached, client.edition("es", snapshot).first)
        assertNotSame(cached, client.edition("it", snapshot.copy(session = session.copy(id = "two"))).first)
        val revoked = api(session) { it.response("""{"error":"session"}""", 401) }
        assertEquals("session", assertThrows(Failure::class.java) { revoked.edition("it", snapshot) }.code)
    }
    @Test fun modelCallsHaveSeparateDeadlinesAndNeverRetryOrRedirect() {
        assertTrue(inferenceHttp.callTimeoutMillis > 60_000)
        assertTrue(inferenceHttp.readTimeoutMillis > 60_000)
        assertEquals(25_000, defaultHttp.callTimeoutMillis)
        // The largest edition at 1 Mbit/s, while a stalled transfer still ends early.
        assertTrue(editionHttp.callTimeoutMillis > EDITION_BYTES * 8 / 1000)
        assertEquals(10_000, editionHttp.readTimeoutMillis)
        for (client in listOf(defaultHttp, inferenceHttp, editionHttp)) {
            assertFalse(client.retryOnConnectionFailure)
            assertFalse(client.followRedirects)
            assertFalse(client.followSslRedirects)
        }
    }

    @Test fun conflictingNotModifiedValidatorForcesOneUnconditionalGet() {
        val session = Session(host, cookie, "one", "Reporter", Long.MAX_VALUE)
        val snapshot = Snapshot(session, edition = Edition(emptyList(), Budget(0, 0, 0)),
            editionLanguage = "en", editionTag = "\"old\"")
        var count = 0
        val client = api(session) {
            if (++count == 1) {
                assertEquals("\"old\"", it.header("If-None-Match"))
                it.response("", 304, "ETag", "\"unexpected\"")
            } else {
                assertNull(it.header("If-None-Match"))
                it.response(edition, 200, "ETag", "\"new\"")
            }
        }
        val before = recoveryCount.get()
        val requests = conditionalCount.get()
        val (fresh, tag) = client.edition("en", snapshot)
        assertEquals(before+1, recoveryCount.get())
        assertEquals(requests+1, conditionalCount.get())
        assertEquals(2, count)
        assertEquals("\"new\"", tag)
        assertEquals(5, fresh.budget.limit)
    }

    @Test fun evictedBodyUsesUnconditionalReadEvenWithStaleTag() {
        var requests = 0
        val client = api {
            requests++
            assertNull(it.header("If-None-Match"))
            it.response(edition, 200, "ETag", "\"new\"")
        }
        val (fresh, tag) = client.edition("it", Snapshot(editionTag = "\"old\"", editionLanguage = "it"))
        assertEquals(1, requests)
        assertEquals(5, fresh.budget.limit)
        assertEquals("\"new\"", tag)
    }

    @Test fun streamedEditionHasMeasuredProgressAndSupportsCancellation() {
        val percentages = mutableListOf<Int>()
        val http = OkHttpClient.Builder().addInterceptor { it.request().response(edition) }.build()
        Api(host, null, http, { percentages.add(it) }).edition("en", Snapshot())
        assertEquals(100, percentages.last())
        var cleared = false
        assertThrows(kotlinx.coroutines.CancellationException::class.java) {
            Api(host, null, http, active = { if (it != null) it.cancel() else cleared = true }).edition("en", Snapshot())
        }
        assertTrue(cleared)
        var current: Call? = null
        var reachedBody = false
        val large = OkHttpClient.Builder().addInterceptor { it.request().response(" ".repeat(32768) + edition) }.build()
        assertThrows(kotlinx.coroutines.CancellationException::class.java) {
            Api(host, null, large, progress = {
                reachedBody = it in 1..99
                requireNotNull(current).cancel()
            }, active = { current = it }).edition("en", Snapshot())
        }
        assertTrue(reachedBody)
        assertNull(current)
    }

    @Test fun chunkedProgressNeverInventsAPercentage() {
        val percentages = mutableListOf<Int>()
        val body = object:ResponseBody() {
            private val bytes=Buffer().writeUtf8(edition)
            override fun contentType():MediaType? = null
            override fun contentLength() = -1L
            override fun source() = bytes
        }
        Api(host,progress={percentages.add(it)}).streamEdition(body)
        assertEquals(listOf(-1),percentages)
    }

    @Test fun compressedEditionReportsProgressFromItsUncompressedSize() {
        val percentages = mutableListOf<Int>()
        val text = " ".repeat(32768) + edition
        val bytes = Buffer().writeUtf8(text)
        val body = object:ResponseBody() {
            override fun contentType():MediaType? = null
            override fun contentLength() = -1L
            override fun source() = bytes
        }
        Api(host,progress={percentages.add(it)}).streamEdition(body, size = text.encodeToByteArray().size.toLong())
        assertTrue(percentages.first() in 1..99)
        assertEquals(100,percentages.last())
    }

    @Test fun responseLimitsApplyBeforeDecodingAndPreserveCache() {
        val snapshot = Snapshot(edition = Edition(emptyList(), Budget(0, 9, 0)))
        val client = api { it.response("x".repeat(EDITION_BYTES.toInt() + 1)) }
        assertThrows(ResponseTooLarge::class.java) { client.edition("it", snapshot) }
        assertEquals(9, snapshot.edition?.budget?.limit)
        assertThrows(ResponseTooLarge::class.java) { api { it.response("x".repeat(530_000)) }.profile() }
    }

    @Test fun duplicateStoryAndSourceIdentifiersAreRejected() {
        val source = Source("r", "Desk", "en", "Original", "2026-01-04")
        val item = Story("id", 1, "Headline", "2026-01-04", "News", "IT", listOf(source))
        for (events in listOf(listOf(item, item), listOf(item.copy(sources = listOf(source, source))))) {
            val text = json.encodeToString(Edition.serializer(), Edition(events, Budget(0, 3, 0)))
            assertThrows(IllegalArgumentException::class.java) { api { it.response(text) }.edition("en", Snapshot()) }
        }
    }

    @Test fun initializedProfilesCommitBeforeEditionAndCheckAcknowledgement() {
        val remote = Revision(5, kotlinx.serialization.json.buildJsonObject {
            put("initialized", kotlinx.serialization.json.JsonPrimitive(true))
        })
        val snapshot = Snapshot().edit(Edit("saved", "news", true))
        val full = payload(remote, merge(remote, snapshot.edits, "it"))
        val next = full.copy(profile = kotlinx.serialization.json.JsonObject(full.profile!! - "language"))
        for (reply in listOf(next, next.copy(revision = 6, profile = null), next.copy(revision = 6))) {
            val requests = mutableListOf<String>()
            val client = api {
                requests += it.method + " " + it.url.encodedPath
                if (it.url.encodedPath.endsWith("/edition")) it.response("{}", 503)
                else it.response(json.encodeToString(Revision.serializer(), if (it.method == "GET") remote else reply))
            }
            if (reply.revision == 5L || reply.profile == null) {
                assertThrows(IllegalArgumentException::class.java) { client.syncProfile(snapshot, "it") }
            } else {
                assertEquals(listOf("news"), client.syncProfile(snapshot, "it").profile.saved)
            }
            assertEquals(listOf("GET /api/v1/me/profile", "PUT /api/v1/me/profile"), requests)
        }
    }

    @Test fun rebaseRetriesRefreshInitialEditionAndRespectDefaults() {
        var editions = 0
        var puts = 0
        val client = api {
            when {
                it.url.encodedPath.endsWith("/edition") -> {
                    editions++
                    it.response(edition.replace("{\"events\"", "{\"defaultCountries\":[\"ES\"],\"events\""))
                }
                it.method == "PUT" -> {
                    if (++puts < 3) it.response("""{"error":"conflict"}""", 409)
                    else {
                        val body = Buffer().also { b -> it.body!!.writeTo(b) }.readUtf8()
                        val submitted = json.decodeFromString<Revision>(body)
                        it.response(json.encodeToString(Revision.serializer(), submitted.copy(revision = submitted.revision + 1)))
                    }
                }
                else -> it.response("""{"revision":$puts}""")
            }
        }
        assertEquals(listOf("ES"), client.syncProfile(Snapshot(), "en").profile.pins)
        assertEquals(3, puts)
        assertEquals(3, editions)
    }

    @Test fun loginProjectionRequiresUserFieldsAndIgnoresExtensions() {
        for (federated in listOf(false, true)) {
            fun parse(text: String): Session {
                val client = api { it.response(text, 200, "Set-Cookie", "$cookie; Path=/; Secure; HttpOnly; Max-Age=600") }
                return if (federated) client.exchange("code", "proof") else client.login("reader", "password")
            }
            assertEquals("one", parse("""{"user":{"session":"one","name":"Reporter","new":true},"other":true}""").id)
            assertThrows(IllegalArgumentException::class.java) { parse("""{"user":{"session":"one"}}""") }
            assertThrows(IllegalArgumentException::class.java) { parse("""{"user":{"name":"Reporter"}}""") }
        }
    }

    @Test fun switchedServerOrReaderNeverReceivesOldEditionTag() {
        val session = Session(host, cookie, "one", "Reporter", Long.MAX_VALUE)
        val snapshot = Snapshot(session, edition = Edition(emptyList(), Budget(0, 9, 0)), editionTag = "old",
            editionLanguage = "en")
        val client = api(session) {
            assertNull(it.header("If-None-Match"))
            it.response(edition)
        }
        client.edition("en", snapshot.copy(session = null))
        client.edition("en", snapshot.copy(session = session.copy(origin = "https://other.example.org")))
        client.edition("en", snapshot.copy(session = session.copy(id = "different")))
    }

    @Test fun rebaseNeverReturnsPreConflictEvidenceAfterAnotherClientInitialized() {
        var conflict = false
        val client = api {
            when {
                it.url.encodedPath.endsWith("/edition") -> it.response(edition)
                it.method == "PUT" -> {
                    conflict = true
                    it.response("""{"error":"conflict"}""", 409)
                }
                conflict -> it.response("""{"revision":1,"profile":{"language":"en","initialized":true}}""")
                else -> it.response("""{"revision":0}""")
            }
        }
        val result = client.syncProfile(Snapshot(), "en")
        assertTrue(conflict)
        assertTrue(result.conflicted)
        assertNull(result.initialEdition)
    }

    @Test fun comparisonNeverCarriesAnEmptyQuestionOrFollowsARedirect() {
        val story = Story("id", 1, "Headline", "2026-03-07", "Topic", "ES", emptyList())
        val requests = mutableListOf<Request>()
        val client = api { request ->
            requests += request
            request.response("", 307, "Location", "https://receiver.example.org/redirect")
        }
        assertThrows(IllegalArgumentException::class.java) { client.generate(story, "it", "  ", "secret") }
        assertTrue(requests.isEmpty())
        assertThrows(Failure::class.java) { client.generate(story, "it", null, "secret") }
        val request = requests.single()
        assertTrue(request.url.encodedPath.endsWith("/syntheses"))
        assertFalse(Buffer().also { request.body!!.writeTo(it) }.readUtf8().contains("question"))
        assertThrows(Failure::class.java) { client.generate(story, "it", "Question?", "secret") }
        assertEquals(2, requests.size)
        assertTrue(requests.last().url.encodedPath.endsWith("/ask"))
        assertTrue(requests.all { it.url.host == "news.example.org" })
        assertEquals("https://news.example.org:7443", origin("HtTpS://News.Example.Org:7443/"))
    }

    @Test fun unconfiguredProfilesFollowDeviceAndExplicitServerChoiceIsPreserved() {
        val unset = api { it.response("""{"revision":1,"profile":{"initialized":true}}""") }
        val fresh = unset.syncProfile(Snapshot(), "de")
        assertTrue(fresh.followSystem)
        assertEquals("de", fresh.profile.language)
        val configured = api { it.response("""{"revision":2,"profile":{"language":"fr","initialized":true}}""") }
        val selected = configured.syncProfile(Snapshot(), "de")
        assertFalse(selected.followSystem)
        assertEquals("fr", selected.profile.language)
        val overridden = configured.syncProfile(Snapshot(followSystem = true), "de")
        assertTrue(overridden.followSystem)
        assertEquals("de", overridden.profile.language)
    }

    @Test fun aCallDeadlineIsAnErrorWhileAStopIsNot() {
        fun waiting(client: OkHttpClient.Builder, stop: Boolean) = client.addInterceptor { chain ->
            if (stop) chain.call().cancel()
            while (!chain.call().isCanceled()) Thread.sleep(5)
            throw java.io.IOException("Canceled")
        }.build()
        val slow = waiting(OkHttpClient.Builder().callTimeout(50, java.util.concurrent.TimeUnit.MILLISECONDS), false)
        assertThrows(java.io.InterruptedIOException::class.java) { Api("https://news.example.org", http = slow).profile() }
        assertThrows(kotlinx.coroutines.CancellationException::class.java) {
            Api("https://news.example.org", http = waiting(OkHttpClient.Builder(), true)).profile()
        }
    }
}
