package dev.ingenious.android.notify

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import dev.ingenious.android.MainActivity
import dev.ingenious.android.R
import dev.ingenious.core.Channel
import dev.ingenious.core.InboxItem
import dev.ingenious.core.InboxKind
import dev.ingenious.core.channel

/** Raises and takes down inbox notifications (#592). */
class Notifier(private val context: Context) {
    private val manager = NotificationManagerCompat.from(context)

    /** Creates a channel for each group, named in the app's language, so each can be muted. */
    fun createChannels() {
        val system = context.getSystemService(NotificationManager::class.java) ?: return
        for (channel in Channel.entries) {
            val importance = when (channel) {
                Channel.Approvals -> NotificationManager.IMPORTANCE_HIGH
                Channel.Captures, Channel.Routines -> NotificationManager.IMPORTANCE_LOW
                else -> NotificationManager.IMPORTANCE_DEFAULT
            }
            system.createNotificationChannel(
                NotificationChannel(channel.id, context.getString(channelName(channel)), importance),
            )
        }
    }

    fun post(item: InboxItem) {
        if (!manager.areNotificationsEnabled()) return
        val open = Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .putInboxItem(item)
        val tap = PendingIntent.getActivity(
            context,
            item.id.hashCode(),
            open,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, item.kind.channel.id)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(context.getString(kindName(item.kind)))
            .setContentText(item.title)
            .setWhen(item.createdAt)
            .setShowWhen(true)
            .setAutoCancel(true)
            .setContentIntent(tap)
            .build()
        try {
            manager.notify(item.id, 0, notification)
        } catch (_: SecurityException) {
            // The user turned notifications off since the check above.
        }
    }

    fun cancel(id: String) = manager.cancel(id, 0)
}

private fun channelName(channel: Channel): Int = when (channel) {
    Channel.Approvals -> R.string.android_notify_channel_approvals
    Channel.Runs -> R.string.android_notify_channel_runs
    Channel.Reviews -> R.string.android_notify_channel_reviews
    Channel.Routines -> R.string.android_notify_channel_routines
    Channel.Usage -> R.string.android_notify_channel_usage
    Channel.Captures -> R.string.android_notify_channel_captures
}

private fun kindName(kind: InboxKind): Int = when (kind) {
    InboxKind.ApprovalRequested -> R.string.android_inbox_kind_approvalRequested
    InboxKind.AgentQuestion -> R.string.android_inbox_kind_agentQuestion
    InboxKind.RunFinished -> R.string.android_inbox_kind_runFinished
    InboxKind.RunFailed -> R.string.android_inbox_kind_runFailed
    InboxKind.ReviewCompleted -> R.string.android_inbox_kind_reviewCompleted
    InboxKind.ScanCompleted -> R.string.android_inbox_kind_scanCompleted
    InboxKind.RoutineDelivered -> R.string.android_inbox_kind_routineDelivered
    InboxKind.UsageAlert -> R.string.android_inbox_kind_usageAlert
    InboxKind.Capture -> R.string.android_inbox_kind_capture
}

private const val EXTRA_ID = "dev.ingenious.inbox.id"
private const val EXTRA_KIND = "dev.ingenious.inbox.kind"
private const val EXTRA_TITLE = "dev.ingenious.inbox.title"
private const val EXTRA_SESSION = "dev.ingenious.inbox.session"
private const val EXTRA_CALL = "dev.ingenious.inbox.call"
private const val EXTRA_AT = "dev.ingenious.inbox.at"

private fun Intent.putInboxItem(item: InboxItem): Intent = this
    .putExtra(EXTRA_ID, item.id)
    .putExtra(EXTRA_KIND, item.kind.wire)
    .putExtra(EXTRA_TITLE, item.title)
    .putExtra(EXTRA_SESSION, item.sessionId)
    .putExtra(EXTRA_CALL, item.callId)
    .putExtra(EXTRA_AT, item.createdAt)

/** The inbox event a notification's tap carries, if any. */
fun Intent.inboxItem(): InboxItem? {
    val id = getStringExtra(EXTRA_ID) ?: return null
    val kind = getStringExtra(EXTRA_KIND)?.let(InboxKind::of) ?: return null
    return InboxItem(
        id = id,
        kind = kind,
        title = getStringExtra(EXTRA_TITLE).orEmpty(),
        sessionId = getStringExtra(EXTRA_SESSION),
        callId = getStringExtra(EXTRA_CALL),
        read = false,
        createdAt = getLongExtra(EXTRA_AT, 0),
    )
}
