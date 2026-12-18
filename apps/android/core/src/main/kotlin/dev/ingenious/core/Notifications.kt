package dev.ingenious.core

import kotlinx.serialization.Serializable

/**
 * The notification channels inbox events are sorted into (#592), so each
 * group can be muted in Android's settings on its own.
 */
enum class Channel(val id: String) {
    Approvals("approvals"),
    Runs("runs"),
    Reviews("reviews"),
    Routines("routines"),
    Usage("usage"),
    Captures("captures"),
}

val InboxKind.channel: Channel
    get() = when (this) {
        InboxKind.ApprovalRequested, InboxKind.AgentQuestion -> Channel.Approvals
        InboxKind.RunFinished, InboxKind.RunFailed -> Channel.Runs
        InboxKind.ReviewCompleted, InboxKind.ScanCompleted -> Channel.Reviews
        InboxKind.RoutineDelivered -> Channel.Routines
        InboxKind.UsageAlert -> Channel.Usage
        InboxKind.Capture -> Channel.Captures
    }

/** What the poller remembers between runs. */
@Serializable
data class NotifyState(
    /** Events up to this time were already considered; null before the first poll. */
    val watermark: Long? = null,
    /** Events shown as notifications that may still need taking down. */
    val shown: Set<String> = emptySet(),
)

/** What one poll should do. */
data class NotifyPlan(
    val post: List<InboxItem>,
    val cancel: Set<String>,
    val next: NotifyState,
)

/** How many notifications one poll posts at most, so a backlog can't flood the phone. */
const val MAX_POSTED_PER_POLL = 5

/**
 * Works out which inbox events to raise as notifications: unread ones
 * newer than the last poll. The first poll only sets the watermark, so
 * pairing a phone doesn't replay the whole inbox. Notifications whose
 * events were read or answered elsewhere are taken down.
 */
fun planNotifications(state: NotifyState, inbox: List<InboxItem>): NotifyPlan {
    val newest = inbox.maxOfOrNull { it.createdAt }
    val watermark = state.watermark
    if (watermark == null) {
        return NotifyPlan(emptyList(), emptySet(), NotifyState(newest ?: 0, emptySet()))
    }
    val unread = inbox.filter { !it.read }.map { it.id }.toSet()
    val cancel = state.shown - unread
    val post = inbox
        .filter { !it.read && it.createdAt > watermark && it.id !in state.shown }
        .sortedBy { it.createdAt }
        .takeLast(MAX_POSTED_PER_POLL)
    val shown = (state.shown - cancel) + post.map { it.id }
    return NotifyPlan(post, cancel, NotifyState(maxOf(watermark, newest ?: watermark), shown))
}
