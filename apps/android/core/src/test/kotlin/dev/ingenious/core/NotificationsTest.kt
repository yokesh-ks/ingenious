package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals

class NotificationsTest {
    private fun item(id: String, at: Long, read: Boolean = false, kind: InboxKind = InboxKind.RunFinished) =
        InboxItem(id, kind, "Title", "s1", null, read, at)

    @Test
    fun the_first_poll_only_sets_the_watermark() {
        val plan = planNotifications(NotifyState(), listOf(item("a", 10), item("b", 20)))
        assertEquals(emptyList(), plan.post)
        assertEquals(NotifyState(20, emptySet()), plan.next)
    }

    @Test
    fun new_unread_events_are_posted_once_and_read_ones_are_taken_down() {
        val first = planNotifications(NotifyState(20), listOf(item("a", 10), item("b", 25), item("c", 30, read = true)))
        assertEquals(listOf("b"), first.post.map { it.id })
        assertEquals(NotifyState(30, setOf("b")), first.next)

        val again = planNotifications(first.next, listOf(item("b", 25)))
        assertEquals(emptyList(), again.post)

        val read = planNotifications(again.next, listOf(item("b", 25, read = true), item("d", 40)))
        assertEquals(setOf("b"), read.cancel)
        assertEquals(listOf("d"), read.post.map { it.id })
        assertEquals(setOf("d"), read.next.shown)
    }

    @Test
    fun a_backlog_posts_only_the_newest_few() {
        val inbox = (1..9).map { item("e$it", 100L + it) }
        val plan = planNotifications(NotifyState(50), inbox)
        assertEquals((5..9).map { "e$it" }, plan.post.map { it.id })
    }

    @Test
    fun kinds_share_channels_by_what_they_ask_of_the_user() {
        assertEquals(Channel.Approvals, InboxKind.AgentQuestion.channel)
        assertEquals(Channel.Runs, InboxKind.RunFailed.channel)
        assertEquals(InboxKind.entries.map { it.channel }.toSet(), Channel.entries.toSet())
    }
}
