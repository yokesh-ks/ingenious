package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private fun event(seq: Long, type: String, fields: String = "") =
    AgentEvent.parse("""{"v":"1.0","session_id":"s1","seq":$seq,"ts":0,"type":"$type"${if (fields.isEmpty()) "" else ",$fields"}}""")!!

class TranscriptTest {
    @Test
    fun a_streamed_reply_builds_one_bubble_and_the_completed_step_adds_nothing() {
        val t = listOf(
            event(1, "run_started", """"turn":1,"message":"hi""""),
            event(2, "text_delta", """"text":"Hel""""),
            event(3, "text_delta", """"text":"lo""""),
            event(4, "message_completed", """"turn":1,"step":0,"text":"Hello""""),
            event(5, "run_finished", """"turn":1,"reason":{"kind":"completed"}"""),
        ).fold(Transcript()) { acc, e -> acc.apply(e) }
        assertEquals(listOf(Entry.User("hi"), Entry.Assistant("Hello")), t.entries)
        assertEquals(false, t.running)
        assertEquals(5, t.last)
    }

    @Test
    fun replayed_history_without_pieces_shows_each_completed_step() {
        val t = listOf(
            event(1, "run_started", """"turn":1,"message":null"""),
            event(2, "message_completed", """"text":"One""""),
            event(3, "message_completed", """"text":"Two""""),
        ).fold(Transcript()) { acc, e -> acc.apply(e) }
        assertEquals(listOf(Entry.Assistant("One\n\nTwo")), t.entries)
        assertTrue(t.running)
    }

    @Test
    fun a_sent_message_waits_until_its_run_starts_and_old_events_are_skipped() {
        var t = Transcript().apply(event(3, "error", """"message":"x"""")).sent("hey")
        assertEquals(Entry.User("hey", pending = true), t.entries.last())
        t = t.apply(event(2, "run_started", """"message":"hey""""))
        assertEquals(Entry.User("hey", pending = true), t.entries.last())
        t = t.apply(event(4, "run_started", """"message":"hey""""))
        assertEquals(listOf(Entry.Problem("x"), Entry.User("hey")), t.entries)
        assertEquals(Transcript().sent("a").unsent("a").entries, emptyList())
    }

    @Test
    fun approvals_are_kept_until_answered_or_the_run_ends() {
        var t = Transcript().apply(
            event(1, "approval_requested", """"call_id":"c1","kind":"command","command":"rm -rf build","path":null,"diff":null"""),
        )
        assertEquals(ApprovalRequest("c1", "command", "rm -rf build", null, null), t.approvals["c1"])
        assertEquals(Entry.Waiting("c1"), t.entries.last())
        t = t.apply(event(2, "approval_resolved", """"call_id":"c1","decision":"approve""""))
        assertNull(t.approvals["c1"])
        t = t.apply(event(3, "approval_requested", """"call_id":"c2","kind":"edit""""))
            .apply(event(4, "run_finished", """"reason":{"kind":"error","code":"x","message":"No model"}"""))
        assertEquals(emptyMap(), t.approvals)
        assertEquals(Entry.Failed("No model"), t.entries.last())
        assertEquals(Entry.Stopped, t.apply(event(5, "run_finished", """"reason":{"kind":"interrupted"}""")).entries.last())
    }

    @Test
    fun events_of_another_major_version_or_without_a_sequence_are_dropped() {
        assertNull(AgentEvent.parse("""{"v":"2.0","seq":1,"type":"text_delta"}"""))
        assertNull(AgentEvent.parse("""{"v":"1.0","type":"text_delta"}"""))
        assertNull(AgentEvent.parse("not json"))
        assertEquals(1, Transcript().apply(event(1, "something_new")).last)
    }
}
