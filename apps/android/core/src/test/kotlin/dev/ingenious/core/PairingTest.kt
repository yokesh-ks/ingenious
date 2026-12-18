package dev.ingenious.core

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

class PairingTest {
    @Test
    fun a_pairing_link_gives_the_host_and_the_code() {
        assertEquals(
            ParsedLink.Link("http://192.168.1.5:3000", "ab12-cd34"),
            PairingLink.parse("  http://192.168.1.5:3000/pair?code=ab12-cd34 "),
        )
        assertEquals(
            ParsedLink.Link("https://box.local", "x y"),
            PairingLink.parse("https://box.local/pair?x=1&code=x%20y"),
        )
        assertEquals(
            ParsedLink.Link("http://[fe80::1]:3000", "c"),
            PairingLink.parse("http://[fe80::1]:3000/pair?code=c"),
        )
    }

    @Test
    fun what_is_not_a_link_says_why() {
        assertEquals(ParsedLink.Invalid(LinkProblem.Empty), PairingLink.parse(" "))
        assertEquals(ParsedLink.Invalid(LinkProblem.NeedsHost), PairingLink.parse("ab12-cd34"))
        assertEquals(ParsedLink.Invalid(LinkProblem.NotALink), PairingLink.parse("hello there"))
        assertEquals(ParsedLink.Invalid(LinkProblem.Scheme), PairingLink.parse("ftp://host/pair?code=1"))
        assertEquals(ParsedLink.Invalid(LinkProblem.NoCode), PairingLink.parse("http://host:3000/pair"))
    }

    private val link = ParsedLink.Link("http://10.0.0.2:3000", "code1")

    @Test
    fun claiming_sends_the_code_and_keeps_the_token() = runTest {
        val http = FakeHttp { json(200, """{"device_id":"d1","token":"t1"}""") }
        val result = claim(http, link, "Pixel 8", now = 42)
        assertEquals(ClaimResult.Paired(Pairing("http://10.0.0.2:3000", "d1", "t1", 42)), result)
        val request = http.requests.single()
        assertEquals("POST", request.method)
        assertEquals("http://10.0.0.2:3000/api/pairing/claim", request.url)
        val body = Json.parseToJsonElement(request.body!!).jsonObject
        assertEquals("code1", body["code"]!!.jsonPrimitive.content)
        assertEquals("android", body["platform"]!!.jsonPrimitive.content)
        assertEquals("Pixel 8", body["name"]!!.jsonPrimitive.content)
    }

    @Test
    fun claim_failures_are_told_apart() = runTest {
        suspend fun failure(answer: HttpResponse?) =
            (claim(FakeHttp { answer }, link, "p", 0) as ClaimResult.Failed).failure

        assertEquals(PairingFailure.Unreachable(link.host), failure(null))
        assertEquals(PairingFailure.WrongCode, failure(json(403, """{"error":"expired"}""")))
        assertEquals(PairingFailure.Refused(link.host, 500), failure(json(500, "")))
        assertEquals(PairingFailure.BadAnswer(link.host), failure(json(200, "<html>")))
        assertIs<PairingFailure.BadAnswer>(failure(json(200, """{"device_id":"d1"}""")))
    }
}
