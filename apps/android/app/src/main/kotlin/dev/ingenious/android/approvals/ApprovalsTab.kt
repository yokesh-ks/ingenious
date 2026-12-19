package dev.ingenious.android.approvals

import android.text.format.DateUtils
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.chat.Centered
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.ChatSession
import dev.ingenious.core.Connection
import dev.ingenious.core.Delivery
import dev.ingenious.core.InboxItem
import dev.ingenious.core.Outcome
import dev.ingenious.core.answer
import dev.ingenious.core.listPendingApprovals
import dev.ingenious.core.markInboxRead
import kotlinx.coroutines.launch

/** The Approvals tab (#589): what agents wait on, and answering it. */
@Composable
fun ApprovalsTab(container: AppContainer, connection: Connection) {
    var open by remember { mutableStateOf<InboxItem?>(null) }
    var reload by remember { mutableIntStateOf(0) }
    val current = open
    if (current == null) {
        PendingList(container, connection, reload, onOpen = { open = it }, onRefresh = { reload += 1 })
    } else {
        BackHandler { open = null }
        ApprovalDetail(container, connection, current, onDone = { open = null; reload += 1 })
    }
}

private sealed interface Pending {
    data object Loading : Pending
    data class Loaded(val items: List<InboxItem>) : Pending
    data class Failed(val failure: ChatFailure) : Pending
}

@Composable
private fun PendingList(
    container: AppContainer,
    connection: Connection,
    reload: Int,
    onOpen: (InboxItem) -> Unit,
    onRefresh: () -> Unit,
) {
    var state by remember { mutableStateOf<Pending>(Pending.Loading) }
    LaunchedEffect(reload) {
        state = when (val result = listPendingApprovals(container.http, connection.pairing)) {
            is Outcome.Ok -> Pending.Loaded(result.value)
            is Outcome.Failed -> Pending.Failed(result.failure)
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr(R.string.android_tab_approvals), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            TextButton(onClick = onRefresh) { Text(tr(R.string.android_chats_refresh)) }
        }
        when (val s = state) {
            Pending.Loading -> Centered(tr(R.string.android_approvals_loading))
            is Pending.Failed -> Centered(failureText(s.failure, connection.pairing.host))
            is Pending.Loaded -> if (s.items.isEmpty()) {
                Centered(tr(R.string.android_approvals_empty))
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    items(s.items, key = { it.id }) { item ->
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onOpen(item) }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        ) {
                            Text(item.title.ifBlank { tr(R.string.android_chats_untitled) }, style = MaterialTheme.typography.bodyLarge)
                            Text(
                                tr(R.string.android_approvals_asked, "time" to relative(item.createdAt)),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

internal fun relative(at: Long): String =
    DateUtils.getRelativeTimeSpanString(at, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString()

/**
 * One approval: the session's events are read to show what the agent
 * wants to do, so the phone never answers blind.
 */
@Composable
internal fun ApprovalDetail(container: AppContainer, connection: Connection, item: InboxItem, onDone: () -> Unit) {
    val sessionId = item.sessionId ?: return
    val callId = item.callId ?: return
    val pairing = connection.pairing
    val session = remember(item.id) { ChatSession(container.http, pairing, sessionId) }
    LaunchedEffect(session) { session.run() }
    val transcript by session.transcript.collectAsStateWithLifecycle()
    val request = transcript.approvals[callId]
    var seen by remember { mutableStateOf(false) }
    LaunchedEffect(request != null) { if (request != null) seen = true }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val stale = tr(R.string.android_approvals_stale)
    val scope = rememberCoroutineScope()
    var failure by remember { mutableStateOf<ChatFailure?>(null) }
    var queuedAnswer by remember { mutableStateOf(false) }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        TextButton(onClick = onDone) { Text(tr(R.string.android_approvals_back)) }
        Text(item.title.ifBlank { tr(R.string.android_chats_untitled) }, style = MaterialTheme.typography.titleLarge)
        when {
            request != null -> ApprovalCard(request, busy, onAnswer = { decision ->
                busy = true
                problem = null
                failure = null
                scope.launch {
                    when (val result = container.queue.answer(container.http, pairing, sessionId, callId, decision)) {
                        Delivery.Sent -> onDone()
                        // Kept busy: the answer is on its way and can't be given twice.
                        Delivery.Queued -> {
                            queuedAnswer = true
                            return@launch
                        }
                        is Delivery.Failed -> if (result.failure == ChatFailure.Gone) {
                            markInboxRead(container.http, pairing, item.id)
                            problem = stale
                        } else {
                            failure = result.failure
                        }
                    }
                    busy = false
                }
            })
            seen -> Text(tr(R.string.android_approvals_answered))
            else -> Text(tr(R.string.android_approvals_reading))
        }
        if (queuedAnswer) Text(tr(R.string.android_queue_answerQueued))
        val message = problem ?: failure?.let { failureText(it, pairing.host) }
        if (message != null) {
            Text(
                message,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}
