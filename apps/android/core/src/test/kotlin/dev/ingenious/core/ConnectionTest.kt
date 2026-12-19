package dev.ingenious.core

import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** No jitter, so the waits are exact. */
private object NoJitter : Random() {
    override fun nextBits(bitCount: Int): Int = 0
}

class ConnectionTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    private fun reply(granted: String, device: String = "d1", version: Int = 1, min: Int = 1) =
        json(200, """{"host":{"version":$version,"min_version":$min,"capabilities":[]},"granted":$granted,"device_id":"$device"}""")

    @Test
    fun the_handshake_asks_for_the_phone_capabilities_with_the_token() = runTest {
        val http = FakeHttp { reply("""["chat","usage"]""") }
        val result = handshake(http, pairing)
        assertEquals(Handshake.Connected(setOf(Capability.Chat, Capability.Usage), 1), result)
        val request = http.requests.single()
        assertEquals("http://10.0.0.2:3000/api/protocol/handshake", request.url)
        assertEquals("Bearer t1", request.headers["Authorization"])
        val requested = Json.parseToJsonElement(request.body!!).jsonObject["requested"]!!.jsonArray
            .map { it.jsonPrimitive.content }.toSet()
        assertEquals(REQUESTED.map { it.wire }.toSet(), requested)
        assertEquals(false, "file_operations" in requested)
    }

    @Test
    fun handshake_outcomes_are_told_apart() = runTest {
        assertEquals(Handshake.Revoked, handshake(FakeHttp { json(401, "") }, pairing))
        assertEquals(Handshake.Revoked, handshake(FakeHttp { reply("[]", device = "other") }, pairing))
        assertEquals(Handshake.Unreachable, handshake(FakeHttp { null }, pairing))
        assertEquals(Handshake.Refused(500), handshake(FakeHttp { json(500, "") }, pairing))
        assertEquals(Handshake.Incompatible(3, 2), handshake(FakeHttp { reply("[]", version = 3, min = 2) }, pairing))
        assertEquals(Handshake.Connected(emptySet(), 1), handshake(FakeHttp { reply("""["nonsense"]""") }, pairing))
    }

    @Test
    fun granted_capabilities_gate_the_screens() {
        assertEquals(emptyList(), emptySet<Capability>().screens())
        assertEquals(listOf(Screen.Chats), setOf(Capability.Chat).screens())
        assertEquals(listOf(Screen.Inbox), setOf(Capability.BotApprovals).screens())
        assertEquals(
            listOf(Screen.Chats, Screen.Approvals, Screen.Sessions, Screen.Inbox, Screen.Usage),
            REQUESTED.screens(),
        )
    }

    @Test
    fun backoff_doubles_up_to_the_cap() {
        val backoff = Backoff(base = 1_000, max = 8_000, random = NoJitter)
        assertEquals(listOf(1_000L, 2_000, 4_000, 8_000, 8_000), (1..5).map(backoff::delayFor))
        val jittered = Backoff(base = 1_000, max = 30_000)
        repeat(50) { assertEquals(true, jittered.delayFor(2) in 2_000..2_400) }
    }

    @Test
    fun the_connection_reconnects_with_backoff_and_reads_the_language() = runTest {
        var up = false
        val http = FakeHttp { request ->
            when {
                !up -> null
                request.url.endsWith("/handshake") -> reply("""["chat"]""")
                request.url.endsWith("/settings/interface") -> json(200, """{"language":"ta"}""")
                else -> null
            }
        }
        val languages = mutableListOf<String?>()
        val connection = Connection(
            http,
            pairing,
            Backoff(base = 1_000, max = 8_000, random = NoJitter),
            heartbeatMs = 30_000,
            onLanguage = { languages += it },
        )
        backgroundScope.launch { connection.run() }
        runCurrent()
        assertEquals(Link.Waiting(1, 1_000), connection.state.value)
        advanceTimeBy(1_001)
        assertEquals(Link.Waiting(2, 2_000), connection.state.value)
        up = true
        advanceTimeBy(2_001)
        val connected = assertIs<Link.Connected>(connection.state.value)
        assertEquals(listOf(Screen.Chats), connected.screens)
        assertEquals(listOf<String?>("ta"), languages)
        assertEquals(setOf(Capability.Chat), connection.granted)
    }

    @Test
    fun try_now_skips_the_wait_and_a_revoke_ends_the_run() = runTest {
        var revoked = false
        val http = FakeHttp { if (revoked) json(401, "") else null }
        val connection = Connection(http, pairing, Backoff(base = 60_000, max = 60_000, random = NoJitter))
        val job = backgroundScope.launch { connection.run() }
        runCurrent()
        assertIs<Link.Waiting>(connection.state.value)
        revoked = true
        connection.retryNow()
        runCurrent()
        assertEquals(Link.Revoked, connection.state.value)
        assertEquals(true, job.isCompleted)
    }
}
