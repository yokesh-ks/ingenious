package dev.ingenious.android.sessions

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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Button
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
import dev.ingenious.android.chat.Centered
import dev.ingenious.android.chat.EntryView
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.Capability
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.ChatSession
import dev.ingenious.core.Connection
import dev.ingenious.core.Feed
import dev.ingenious.core.Link
import dev.ingenious.core.Outcome
import dev.ingenious.core.SessionSummary
import dev.ingenious.core.listSessions
import dev.ingenious.core.stopSession

/** How many of a session's last lines its page shows. */
private const val RECENT = 30

/** The Sessions tab (#590): what's running on the host, and stopping it. */
@Composable
fun SessionsTab(container: AppContainer, connection: Connection) {
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var title by rememberSaveable { mutableStateOf("") }
    val current = open
    if (current == null) {
        SessionList(container, connection, onOpen = { open = it.id; title = it.title })
    } else {
        BackHandler { open = null }
        SessionDetail(container, connection, current, title, onBack = { open = null })
    }
}

private sealed interface ListState {
    data object Loading : ListState
    data class Loaded(val sessions: List<SessionSummary>) : ListState
    data class Failed(val failure: ChatFailure) : ListState
}

@Composable
private fun SessionList(container: AppContainer, connection: Connection, onOpen: (SessionSummary) -> Unit) {
    var state by remember { mutableStateOf<ListState>(ListState.Loading) }
    var reload by remember { mutableIntStateOf(0) }
    LaunchedEffect(reload) {
        state = when (val result = listSessions(container.http, connection.pairing)) {
            is Outcome.Ok -> ListState.Loaded(result.value)
            is Outcome.Failed -> ListState.Failed(result.failure)
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr(R.string.android_tab_sessions), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            TextButton(onClick = { reload += 1 }) { Text(tr(R.string.android_chats_refresh)) }
        }
        when (val s = state) {
            ListState.Loading -> Centered(tr(R.string.android_sessions_loading))
            is ListState.Failed -> Centered(failureText(s.failure, connection.pairing.host))
            is ListState.Loaded -> if (s.sessions.isEmpty()) {
                Centered(tr(R.string.android_sessions_empty))
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    items(s.sessions, key = { it.id }) { session ->
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onOpen(session) }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        ) {
                            Text(session.title.ifBlank { tr(R.string.android_chats_untitled) }, style = MaterialTheme.typography.bodyLarge)
                            val where = session.project ?: tr(R.string.android_sessions_chat)
                            val status = when {
                                session.awaitingApproval -> tr(R.string.android_chats_waiting)
                                session.running -> tr(R.string.android_chats_running)
                                else -> tr(R.string.android_sessions_idle)
                            }
                            Text(
                                tr(R.string.android_sessions_line, "place" to where, "status" to status),
                                style = MaterialTheme.typography.bodySmall,
                                color = if (session.running || session.awaitingApproval) MaterialTheme.colorScheme.primary
                                else MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

@Composable
private fun SessionDetail(container: AppContainer, connection: Connection, id: String, title: String, onBack: () -> Unit) {
    val session = remember(id) { ChatSession(container.http, connection.pairing, id) }
    LaunchedEffect(session) { session.run() }
    val transcript by session.transcript.collectAsStateWithLifecycle()
    val feed by session.feed.collectAsStateWithLifecycle()
    val link by connection.state.collectAsStateWithLifecycle()
    // Read from the link, so the Stop button follows a grant that changes while the page is open.
    val granted = (link as? Link.Connected)?.granted.orEmpty()
    val mayControl = Capability.WorkbenchControl in granted
    // The host serves a terminal only to a phone with the terminal grant.
    val mayOpenTerminal = Capability.Terminal in granted
    var showTerminal by remember(id) { mutableStateOf(false) }
    if (showTerminal && mayOpenTerminal) {
        TerminalView(container, connection, id, onBack = { showTerminal = false })
        return
    }
    var stopping by remember(id) { mutableStateOf(false) }
    var stopFailed by remember(id) { mutableStateOf(false) }
    LaunchedEffect(transcript.running) { if (!transcript.running) stopping = false }
    val recent = transcript.entries.takeLast(RECENT)

    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 8.dp)) {
            TextButton(onClick = onBack) { Text(tr(R.string.android_sessions_back)) }
            Text(
                title.ifBlank { tr(R.string.android_chats_untitled) },
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            if (mayOpenTerminal) {
                TextButton(onClick = { showTerminal = true }) { Text(tr(R.string.android_terminal_open)) }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                if (transcript.running) tr(R.string.android_chats_running) else tr(R.string.android_sessions_idle),
                modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            )
            if (transcript.running && mayControl) {
                Button(
                    enabled = !stopping,
                    onClick = {
                        stopFailed = !stopSession(container.http, connection.pairing, id)
                        stopping = !stopFailed
                    },
                ) { Text(if (stopping) tr(R.string.android_sessions_stopping) else tr(R.string.android_sessions_stop)) }
            }
        }
        if (transcript.running && !mayControl) {
            Text(
                tr(R.string.android_sessions_controlOff),
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
        if (stopFailed) {
            Text(
                tr(R.string.android_failure_unreachable, "host" to connection.pairing.host),
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        when (val f = feed) {
            Feed.Gone -> Text(tr(R.string.android_sessions_gone), color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp))
            Feed.NotAllowed -> Text(tr(R.string.android_failure_notAllowed), color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp))
            is Feed.Reconnecting -> Text(
                tr(R.string.android_chat_reconnecting, "seconds" to (f.retryInMs + 999) / 1000),
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
            Feed.Live -> Unit
        }
        if (recent.isEmpty()) {
            Centered(tr(R.string.android_sessions_noOutput))
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                itemsIndexed(recent) { _, entry -> EntryView(entry) }
            }
        }
    }
}
