package io.theficos.riscontro

import okhttp3.*
import okhttp3.ResponseBody.Companion.toResponseBody
import okio.Buffer
import org.junit.Assert.*
import org.junit.Test

class ApiTest {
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
}
