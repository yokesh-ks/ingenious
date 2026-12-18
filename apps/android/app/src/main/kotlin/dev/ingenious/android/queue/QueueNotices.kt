package dev.ingenious.android.queue

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.ingenious.android.R
import dev.ingenious.android.ui.tr
import dev.ingenious.core.OfflineQueue
import dev.ingenious.core.QueueNotice
import dev.ingenious.core.QueuedAnswer
import dev.ingenious.core.QueuedMessage

/**
 * What the host turned down when the offline queue was sent (#595), each
 * shown until dismissed, so a stale approval answer is never silently lost.
 */
@Composable
fun QueueNotices(queue: OfflineQueue) {
    val notices by queue.notices.collectAsStateWithLifecycle()
    for (notice in notices) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.errorContainer)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                noticeText(notice),
                color = MaterialTheme.colorScheme.onErrorContainer,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            )
            TextButton(onClick = { queue.dismiss(notice) }) { Text(tr(R.string.android_queue_dismiss)) }
        }
    }
}

@Composable
private fun noticeText(notice: QueueNotice): String = when (val item = notice.item) {
    is QueuedAnswer -> when (notice.reason) {
        QueueNotice.REASON_GONE -> tr(R.string.android_queue_notice_answerStale)
        QueueNotice.REASON_NOT_ALLOWED -> tr(R.string.android_queue_notice_answerNotAllowed)
        else -> tr(R.string.android_queue_notice_answerRefused)
    }
    is QueuedMessage -> when (notice.reason) {
        QueueNotice.REASON_GONE -> tr(R.string.android_queue_notice_messageGone, "text" to item.text)
        QueueNotice.REASON_NOT_ALLOWED -> tr(R.string.android_queue_notice_messageNotAllowed, "text" to item.text)
        else -> tr(R.string.android_queue_notice_messageRefused, "text" to item.text)
    }
}
