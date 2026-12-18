package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest

class SessionsTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    @Test
    fun sessions_from_projects_and_chats_come_running_first() = runTest {
        val http = FakeHttp { r ->
            when (r.url.removePrefix(pairing.host)) {
                "/api/projects" -> json(200, """[{"id":"p1","name":"Shop"},{"id":"p2","name":"Broken"}]""")
                "/api/projects/p1/sessions" -> json(
                    200,
                    """[{"id":"a","title":"Idle","updated_at":50,"running":false,"archived":false},
                        {"id":"b","title":"Busy","updated_at":10,"running":true,"archived":false},
                        {"id":"x","title":"Gone","updated_at":99,"running":false,"archived":true}]""",
                )
                "/api/projects/p2/sessions" -> json(500, "")
                "/api/chats" -> json(200, """[{"id":"c","title":"Asks","updated_at":5,"running":false,"awaiting_approval":true,"archived":false}]""")
                else -> null
            }
        }
        val result = listSessions(http, pairing) as Outcome.Ok
        assertEquals(
            listOf(
                SessionSummary("b", "Shop", "Busy", 10, true, false),
                SessionSummary("c", null, "Asks", 5, false, true),
                SessionSummary("a", "Shop", "Idle", 50, false, false),
            ),
            result.value,
        )
    }

    @Test
    fun the_list_fails_only_when_projects_cant_be_read() = runTest {
        assertEquals(Outcome.Failed(ChatFailure.NotAllowed), listSessions(FakeHttp { json(403, "") }, pairing))
    }

    @Test
    fun stop_sends_an_interrupt_on_the_socket_with_the_token() {
        val http = FakeHttp { null }
        assertEquals(true, stopSession(http, pairing, "s1"))
        val socket = http.sockets.single()
        assertEquals(listOf("""{"type":"interrupt","session_id":"s1"}"""), socket.sent)
        assertEquals(true, socket.closed)
        assertEquals("http://10.0.0.2:3000/ws", http.requests.single().url)
        assertEquals("Bearer t1", http.requests.single().headers["Authorization"])
    }
}
