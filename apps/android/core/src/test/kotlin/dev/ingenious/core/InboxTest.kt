package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals

class InboxTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    private val inbox = """[
        {"id":"i1","kind":"run_finished","title":"Fix tests","link":null,"session_id":"s1","call_id":null,"read":false,"created_at":10},
        {"id":"i2","kind":"approval_requested","title":"Fix tests","link":null,"session_id":"s1","call_id":"c1","read":false,"created_at":30},
        {"id":"i3","kind":"approval_requested","title":"Old","link":null,"session_id":"s2","call_id":"c2","read":true,"created_at":20},
        {"id":"i4","kind":"something_new","title":"?","link":null,"session_id":null,"call_id":null,"read":false,"created_at":40}
    ]"""

    @Test
    fun the_inbox_is_newest_first_and_leaves_out_kinds_it_doesnt_know() = runTestBlocking {
        val result = listInbox(FakeHttp { json(200, inbox) }, pairing) as Outcome.Ok
        assertEquals(listOf("i2", "i3", "i1"), result.value.map { it.id })
        assertEquals(InboxItem("i1", InboxKind.RunFinished, "Fix tests", "s1", null, false, 10), result.value[2])
    }

    @Test
    fun pending_approvals_are_the_unread_approval_requests() = runTestBlocking {
        val result = listPendingApprovals(FakeHttp { json(200, inbox) }, pairing) as Outcome.Ok
        assertEquals(listOf("c1"), result.value.map { it.callId })
    }

    @Test
    fun an_answer_posts_the_decision_and_a_stale_one_is_gone() = runTestBlocking {
        val http = FakeHttp { r -> if (r.url.endsWith("/c1")) json(204, "") else json(404, """{"code":"approval_not_found"}""") }
        assertEquals(Outcome.Ok(Unit), answerApproval(http, pairing, "s1", "c1", Decision.Deny))
        val request = http.requests.single()
        assertEquals("http://10.0.0.2:3000/api/sessions/s1/agent-events/approvals/c1", request.url)
        assertEquals("""{"decision":"deny"}""", request.body)
        assertEquals("Bearer t1", request.headers["Authorization"])
        assertEquals(Outcome.Failed(ChatFailure.Gone), answerApproval(http, pairing, "s1", "c9", Decision.Approve))
    }

    @Test
    fun marking_read_posts_to_the_event() = runTestBlocking {
        val http = FakeHttp { json(200, "") }
        markInboxRead(http, pairing, "i2")
        markInboxAllRead(http, pairing)
        assertEquals(
            listOf("http://10.0.0.2:3000/api/inbox/i2/read", "http://10.0.0.2:3000/api/inbox/read-all"),
            http.requests.map { it.url },
        )
    }
}

private fun runTestBlocking(block: suspend () -> Unit) = kotlinx.coroutines.test.runTest { block() }
