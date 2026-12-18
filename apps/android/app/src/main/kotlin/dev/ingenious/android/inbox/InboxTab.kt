package dev.ingenious.android.inbox

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.approvals.ApprovalDetail
import dev.ingenious.android.approvals.relative
import dev.ingenious.android.chat.Centered
import dev.ingenious.android.chat.ChatView
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.Connection
import dev.ingenious.core.InboxItem
import dev.ingenious.core.InboxKind
import dev.ingenious.core.Outcome
import dev.ingenious.core.Screen
import dev.ingenious.core.listInbox
import dev.ingenious.core.markInboxAllRead
import dev.ingenious.core.markInboxRead
import kotlinx.coroutines.launch

/** The Inbox tab (#591): the host's Activity Inbox, newest first. */
@Composable
fun InboxTab(container: AppContainer, connection: Connection, open: (Screen) -> Unit) {
    var item by remember { mutableStateOf<InboxItem?>(null) }
    var reload by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    val opening by container.opening.collectAsStateWithLifecycle()

    fun show(target: InboxItem) {
        // Answering an approval or a question marks it read on the host;
        // reading it here would drop it from the pending approvals.
        val answers = target.kind == InboxKind.ApprovalRequested || target.kind == InboxKind.AgentQuestion
        if (!target.read && !answers) {
            scope.launch { markInboxRead(container.http, connection.pairing, target.id) }
        }
        when {
            target.kind == InboxKind.UsageAlert -> open(Screen.Usage)
            target.sessionId != null -> item = target
        }
    }

    LaunchedEffect(opening) {
        opening?.let {
            container.opening.value = null
            show(it)
        }
    }

    val current = item
    if (current == null) {
        InboxList(container, connection, reload, onOpen = ::show, onReload = { reload += 1 })
        return
    }
    val back = { item = null; reload += 1 }
    BackHandler(onBack = back)
    val sessionId = current.sessionId ?: return
    if (current.kind == InboxKind.ApprovalRequested && !current.read && current.callId != null) {
        ApprovalDetail(container, connection, current, onDone = back)
    } else {
        ChatView(container, connection, sessionId, onBack = back)
    }
}

private sealed interface ListState {
    data object Loading : ListState
    data class Loaded(val items: List<InboxItem>) : ListState
    data class Failed(val failure: ChatFailure) : ListState
}

@Composable
private fun InboxList(
    container: AppContainer,
    connection: Connection,
    reload: Int,
    onOpen: (InboxItem) -> Unit,
    onReload: () -> Unit,
) {
    var state by remember { mutableStateOf<ListState>(ListState.Loading) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(reload) {
        state = when (val result = listInbox(container.http, connection.pairing)) {
            is Outcome.Ok -> ListState.Loaded(result.value)
            is Outcome.Failed -> ListState.Failed(result.failure)
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr(R.string.android_tab_inbox), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            TextButton(onClick = onReload) { Text(tr(R.string.android_chats_refresh)) }
            val anyUnread = (state as? ListState.Loaded)?.items?.any { !it.read } == true
            TextButton(
                enabled = anyUnread,
                onClick = {
                    scope.launch {
                        markInboxAllRead(container.http, connection.pairing)
                        onReload()
                    }
                },
            ) { Text(tr(R.string.android_inbox_readAll)) }
        }
        when (val s = state) {
            ListState.Loading -> Centered(tr(R.string.android_inbox_loading))
            is ListState.Failed -> Centered(failureText(s.failure, connection.pairing.host))
            is ListState.Loaded -> if (s.items.isEmpty()) {
                Centered(tr(R.string.android_inbox_empty))
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    items(s.items, key = { it.id }) { item ->
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onOpen(item) }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        ) {
                            Text(
                                inboxKindText(item.kind),
                                style = MaterialTheme.typography.bodyLarge,
                                fontWeight = if (item.read) FontWeight.Normal else FontWeight.Bold,
                            )
                            if (item.title.isNotBlank()) Text(item.title, style = MaterialTheme.typography.bodyMedium)
                            Text(
                                relative(item.createdAt),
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

/** What an inbox event is, in a few words. */
@Composable
fun inboxKindText(kind: InboxKind): String = when (kind) {
    InboxKind.ApprovalRequested -> tr(R.string.android_inbox_kind_approvalRequested)
    InboxKind.AgentQuestion -> tr(R.string.android_inbox_kind_agentQuestion)
    InboxKind.RunFinished -> tr(R.string.android_inbox_kind_runFinished)
    InboxKind.RunFailed -> tr(R.string.android_inbox_kind_runFailed)
    InboxKind.ReviewCompleted -> tr(R.string.android_inbox_kind_reviewCompleted)
    InboxKind.ScanCompleted -> tr(R.string.android_inbox_kind_scanCompleted)
    InboxKind.RoutineDelivered -> tr(R.string.android_inbox_kind_routineDelivered)
    InboxKind.UsageAlert -> tr(R.string.android_inbox_kind_usageAlert)
    InboxKind.Capture -> tr(R.string.android_inbox_kind_capture)
}
