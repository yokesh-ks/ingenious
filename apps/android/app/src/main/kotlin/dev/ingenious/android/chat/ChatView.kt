package dev.ingenious.android.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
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
import dev.ingenious.android.approvals.ApprovalCard
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.ChatSession
import dev.ingenious.core.Delivery
import dev.ingenious.core.Connection
import dev.ingenious.core.Entry
import dev.ingenious.core.Feed
import dev.ingenious.core.Outcome
import dev.ingenious.core.QueuedMessage
import dev.ingenious.core.answer
import kotlinx.coroutines.launch

/** One open chat: its replies as they stream, and a box to answer in (#588). */
@Composable
fun ChatView(container: AppContainer, connection: Connection, id: String, onBack: () -> Unit) {
    val host = connection.pairing.host
    val session = remember(id) { ChatSession(container.http, connection.pairing, id, queue = container.queue) }
    LaunchedEffect(session) { session.run() }
    val transcript by session.transcript.collectAsStateWithLifecycle()
    val feed by session.feed.collectAsStateWithLifecycle()
    val queuedItems by container.queue.items.collectAsStateWithLifecycle()
    val queued = queuedItems.filterIsInstance<QueuedMessage>().filter { it.session == id }
    var draft by rememberSaveable(id) { mutableStateOf("") }
    var sendFailure by remember { mutableStateOf<ChatFailure?>(null) }
    var answering by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val list = rememberLazyListState()

    LaunchedEffect(transcript.entries.size, transcript.entries.lastOrNull()) {
        if (transcript.entries.isNotEmpty()) list.animateScrollToItem(transcript.entries.lastIndex)
    }

    Column(Modifier.fillMaxSize().imePadding()) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 8.dp)) {
            TextButton(onClick = onBack) { Text(tr(R.string.android_chats_back)) }
            if (transcript.running) {
                Text(tr(R.string.android_chats_running), style = MaterialTheme.typography.bodySmall)
            }
        }
        val feedText = when (val f = feed) {
            Feed.Live -> null
            is Feed.Reconnecting -> tr(R.string.android_chat_reconnecting, "seconds" to (f.retryInMs + 999) / 1000)
            Feed.Gone -> tr(R.string.android_failure_gone)
            Feed.NotAllowed -> tr(R.string.android_failure_notAllowed)
        }
        if (feedText != null) {
            Text(
                feedText,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        LazyColumn(
            state = list,
            modifier = Modifier.weight(1f).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            itemsIndexed(transcript.entries) { _, entry ->
                val request = (entry as? Entry.Waiting)?.let { transcript.approvals[it.callId] }
                if (request != null) {
                    ApprovalCard(
                        request,
                        busy = answering,
                        onAnswer = { decision ->
                            answering = true
                            sendFailure = null
                            scope.launch {
                                val result = container.queue.answer(
                                    container.http,
                                    connection.pairing,
                                    id,
                                    request.callId,
                                    decision,
                                )
                                if (result is Delivery.Failed && result.failure != ChatFailure.Gone) {
                                    sendFailure = result.failure
                                }
                                answering = false
                            }
                        },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                } else {
                    EntryView(entry)
                }
            }
        }
        for (message in queued) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    tr(R.string.android_queue_waiting, "text" to message.text),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { container.queue.remove(message.id) }) { Text(tr(R.string.android_queue_cancel)) }
            }
        }
        sendFailure?.let {
            Text(
                failureText(it, host),
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = draft,
                onValueChange = { draft = it },
                label = { Text(tr(R.string.android_chats_messageLabel)) },
                modifier = Modifier.weight(1f),
                maxLines = 5,
            )
            Button(
                enabled = draft.isNotBlank() && feed != Feed.Gone && feed != Feed.NotAllowed,
                onClick = {
                    val text = draft
                    draft = ""
                    sendFailure = null
                    scope.launch {
                        val result = session.send(text)
                        if (result is Outcome.Failed) {
                            sendFailure = result.failure
                            draft = text
                        }
                    }
                },
            ) { Text(tr(R.string.android_chats_send)) }
        }
    }
}

@Composable
internal fun EntryView(entry: Entry) {
    val colors = MaterialTheme.colorScheme
    when (entry) {
        is Entry.User -> Bubble(entry.text, colors.primaryContainer, Alignment.CenterEnd, faded = entry.pending)
        is Entry.Assistant -> Bubble(entry.text, colors.surfaceContainer, Alignment.CenterStart)
        is Entry.Waiting -> Note(tr(R.string.android_chat_asked))
        Entry.Stopped -> Note(tr(R.string.android_chat_stopped))
        is Entry.Failed -> Note(
            if (entry.reason != null) tr(R.string.android_chat_failedBecause, "reason" to entry.reason)
            else tr(R.string.android_chat_failed),
        )
        is Entry.Problem -> Note(entry.message ?: tr(R.string.android_chat_problem))
    }
}

@Composable
private fun Bubble(text: String, color: androidx.compose.ui.graphics.Color, align: Alignment, faded: Boolean = false) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 12.dp), contentAlignment = align) {
        Text(
            text,
            color = if (faded) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            modifier = Modifier
                .widthIn(max = 520.dp)
                .background(color, RoundedCornerShape(12.dp))
                .padding(horizontal = 12.dp, vertical = 8.dp),
        )
    }
}

@Composable
private fun Note(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp),
    )
}
