package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class QueueTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    private class MemoryStore(var text: String? = null) : QueueStore {
        override fun load() = text
        override fun save(text: String) {
            this.text = text
        }
    }

    private fun queue(store: MemoryStore = MemoryStore()): OfflineQueue {
        var n = 0
        return OfflineQueue(store, clock = { 100L }, newId = { "q${++n}" })
    }

    @Test
    fun queued_actions_survive_a_restart() {
        val store = MemoryStore()
        val first = queue(store)
        first.addMessage("s1", "hello")
        first.addAnswer("s1", "c1", Decision.Approve)
        val again = OfflineQueue(store)
        assertEquals(
            listOf(QueuedMessage("q1", "s1", "hello", 100), QueuedAnswer("q2", "s1", "c1", "approve", 100)),
            again.items.value,
        )
    }

    @Test
    fun a_newer_answer_to_the_same_approval_replaces_the_older() {
        val q = queue()
        q.addAnswer("s1", "c1", Decision.Approve)
        q.addAnswer("s1", "c1", Decision.Deny)
        assertEquals(listOf("deny"), q.items.value.map { (it as QueuedAnswer).decision })
    }

    @Test
    fun flushing_sends_in_order_and_a_stale_answer_becomes_a_notice() = runTestBlocking {
        val q = queue()
        q.addMessage("s1", "first")
        q.addAnswer("s1", "c1", Decision.Approve)
        q.addMessage("s1", "second")
        val http = FakeHttp { r ->
            if (r.url.endsWith("/approvals/c1")) json(404, """{"code":"approval_not_found"}""") else json(202, "")
        }
        val report = q.flush(http, pairing)
        assertEquals(
            listOf(
                "http://10.0.0.2:3000/api/sessions/s1/agent-events/messages",
                "http://10.0.0.2:3000/api/sessions/s1/agent-events/approvals/c1",
                "http://10.0.0.2:3000/api/sessions/s1/agent-events/messages",
            ),
            http.requests.map { it.url },
        )
        assertEquals(listOf("q1", "q3"), report.sent.map { it.id })
        assertEquals(0, report.waiting)
        val notice = q.notices.value.single()
        assertTrue(notice.stale)
        assertEquals("c1", (notice.item as QueuedAnswer).callId)
        q.dismiss(notice)
        assertEquals(emptyList(), q.notices.value)
    }

    @Test
    fun flushing_stops_while_the_host_is_out_of_reach() = runTestBlocking {
        val q = queue()
        q.addMessage("s1", "one")
        q.addMessage("s1", "two")
        val report = q.flush(FakeHttp { null }, pairing)
        assertEquals(2, report.waiting)
        assertEquals(emptyList(), report.sent)
        assertEquals(listOf("one", "two"), q.items.value.map { (it as QueuedMessage).text })
    }

    @Test
    fun a_chat_queues_a_message_it_cant_send() = runTestBlocking {
        val q = queue()
        val chat = ChatSession(FakeHttp { null }, pairing, "s1", queue = q)
        assertEquals(Outcome.Ok(Unit), chat.send("  later  "))
        assertEquals(listOf("later"), q.items.value.map { (it as QueuedMessage).text })
        assertTrue(chat.transcript.value.entries.isEmpty())
        // Without a queue the failure is reported as before.
        val plain = ChatSession(FakeHttp { null }, pairing, "s1")
        assertEquals(Outcome.Failed(ChatFailure.Unreachable), plain.send("now"))
    }

    @Test
    fun an_answer_is_queued_only_when_the_host_is_out_of_reach() = runTestBlocking {
        val q = queue()
        assertEquals(Delivery.Queued, q.answer(FakeHttp { null }, pairing, "s1", "c1", Decision.Approve))
        assertEquals(1, q.items.value.size)
        assertEquals(Delivery.Sent, q.answer(FakeHttp { json(204, "") }, pairing, "s1", "c2", Decision.Approve))
        assertEquals(
            Delivery.Failed(ChatFailure.Gone),
            q.answer(FakeHttp { json(404, "{}") }, pairing, "s1", "c3", Decision.Deny),
        )
        assertEquals(1, q.items.value.size)
    }
}

private fun runTestBlocking(block: suspend () -> Unit) = kotlinx.coroutines.test.runTest { block() }
