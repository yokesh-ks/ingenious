package dev.ingenious.core

import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

private object Steady : Random() {
    override fun nextBits(bitCount: Int): Int = 0
}

private fun sse(seq: Long, type: String, fields: String) =
    "id: $seq\nevent: $type\ndata: {\"v\":\"1.0\",\"session_id\":\"s 1\",\"seq\":$seq,\"ts\":0,\"type\":\"$type\",$fields}\n\n"

class ChatsTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    @Test
    fun the_list_leaves_out_archived_chats_and_keeps_the_hosts_order() = runTest {
        val http = FakeHttp {
            json(
                200,
                """[{"id":"a","title":"Pinned","updated_at":5,"running":true,"pinned":true,"archived":false},
                   {"id":"b","title":"Old","updated_at":9,"running":false,"archived":true},
                   {"id":"c","title":"Asks","updated_at":7,"running":false,"awaiting_approval":true,"archived":false}]""",
            )
        }
        val result = listChats(http, pairing)
        assertEquals(
            Outcome.Ok(listOf(ChatSummary("a", "Pinned", 5, true, false), ChatSummary("c", "Asks", 7, false, true))),
            result,
        )
        assertEquals("Bearer t1", http.requests.single().headers["Authorization"])
    }

    @Test
    fun failures_say_why() = runTest {
        assertEquals(Outcome.Failed(ChatFailure.Unreachable), listChats(FakeHttp { null }, pairing))
        assertEquals(Outcome.Failed(ChatFailure.NotAllowed), listChats(FakeHttp { json(403, "") }, pairing))
        assertEquals(
            Outcome.Failed(ChatFailure.Refused(500, "No model is set up")),
            createChat(FakeHttp { json(500, """{"error":"No model is set up"}""") }, pairing),
        )
    }

    @Test
    fun a_new_chat_is_posted_and_a_message_goes_to_the_event_api() = runTest {
        val http = FakeHttp { r ->
            if (r.url.endsWith("/api/chats")) json(200, """{"id":"s 1","title":"New chat","updated_at":1,"running":false,"archived":false}""")
            else json(202, "")
        }
        val chat = createChat(http, pairing)
        assertEquals("s 1", (chat as Outcome.Ok).value.id)
        assertEquals("POST", http.requests[0].method)
        assertEquals(Outcome.Ok(Unit), sendMessage(http, pairing, "s 1", "hi \"there\""))
        assertEquals("http://10.0.0.2:3000/api/sessions/s%201/agent-events/messages", http.requests[1].url)
        assertEquals("""{"text":"hi \"there\""}""", http.requests[1].body)
    }

    @Test
    fun the_stream_replays_then_resumes_after_the_last_event() = runTest {
        val http = FakeHttp { null }
        var opened = 0
        http.streams = { _ ->
            opened += 1
            when (opened) {
                1 -> listOf(sse(1, "run_started", "\"message\":\"hi\""), "id: 2\nevent: text_delta\ndata: {\"v\":\"1.0\",\"seq\":2") to StreamEnd.Dropped
                else -> listOf(sse(3, "text_delta", "\"text\":\"y\"")) to StreamEnd.Refused(404)
            }
        }
        val chat = ChatSession(http, pairing, "s 1", Backoff(random = Steady))
        val job = launch { chat.run() }
        runCurrent()
        // The second event was cut off mid-way; only whole events count.
        assertEquals(1, chat.transcript.value.last)
        assertEquals(Feed.Reconnecting(1, 1_000), chat.feed.value)
        advanceTimeBy(1_001)
        runCurrent()
        assertEquals("http://10.0.0.2:3000/api/sessions/s%201/agent-events?after=1", http.requests.last().url)
        assertEquals(listOf(Entry.User("hi"), Entry.Assistant("y")), chat.transcript.value.entries)
        assertEquals(Feed.Gone, chat.feed.value)
        job.join()
    }

    @Test
    fun a_refused_message_is_taken_back() = runTest {
        val chat = ChatSession(FakeHttp { json(403, "") }, pairing, "s1")
        assertIs<Outcome.Failed>(chat.send("hello"))
        assertEquals(emptyList(), chat.transcript.value.entries)
        assertEquals(Outcome.Ok(Unit), chat.send("   "))
    }
}
