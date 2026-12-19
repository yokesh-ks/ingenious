package dev.ingenious.android.sessions

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.ui.tr
import dev.ingenious.core.Capability
import dev.ingenious.core.Connection
import dev.ingenious.core.Link
import dev.ingenious.core.TerminalConnection
import dev.ingenious.core.TerminalEnd

private sealed interface TerminalState {
    data object Live : TerminalState
    data class Ended(val end: TerminalEnd) : TerminalState
}

/**
 * A session's terminal (#594). Output streams in and the newest line stays
 * in view while the reader is at the bottom; long output scrolls. Typing
 * stays hidden until the reader asks for it, and is offered only while
 * the phone holds the terminal grant.
 */
@Composable
internal fun TerminalView(container: AppContainer, connection: Connection, id: String, onBack: () -> Unit) {
    BackHandler(onBack = onBack)
    var attempt by remember(id) { mutableIntStateOf(0) }
    val terminal = remember(id, attempt) { TerminalConnection(container.http, connection.pairing, id) }
    var lines by remember(terminal) { mutableStateOf(emptyList<String>()) }
    var state by remember(terminal) { mutableStateOf<TerminalState>(TerminalState.Live) }
    LaunchedEffect(terminal) {
        try {
            val end = terminal.run { lines = terminal.buffer.text }
            state = TerminalState.Ended(end)
        } finally {
            terminal.close()
        }
    }
    val link by connection.state.collectAsStateWithLifecycle()
    val mayType = (link as? Link.Connected)?.granted?.contains(Capability.Terminal) == true
    var typing by remember(id) { mutableStateOf(false) }
    var input by remember(id) { mutableStateOf("") }
    var sendFailed by remember(terminal) { mutableStateOf(false) }

    val list = rememberLazyListState()
    // Follow new output only while the reader is already at the end.
    val atEnd = !list.canScrollForward
    LaunchedEffect(lines.size) {
        if (atEnd && lines.isNotEmpty()) list.scrollToItem(lines.lastIndex)
    }

    fun send(data: String) {
        sendFailed = !terminal.send(data)
    }

    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 8.dp)) {
            TextButton(onClick = onBack) { Text(tr(R.string.android_sessions_back)) }
            Text(
                tr(R.string.android_terminal_title),
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            if (mayType && state == TerminalState.Live) {
                TextButton(onClick = { typing = !typing }) {
                    Text(if (typing) tr(R.string.android_terminal_stopTyping) else tr(R.string.android_terminal_type))
                }
            }
        }
        val ended = state as? TerminalState.Ended
        if (ended != null) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            ) {
                val reason = when (ended.end) {
                    TerminalEnd.Exited -> tr(R.string.android_terminal_exited)
                    TerminalEnd.Closed -> tr(R.string.android_terminal_closed)
                }
                Text(
                    reason,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                )
                TextButton(onClick = { attempt += 1 }) { Text(tr(R.string.android_terminal_reconnect)) }
            }
        }
        LazyColumn(
            state = list,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp),
        ) {
            itemsIndexed(lines) { _, line ->
                Text(
                    line,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodySmall,
                    softWrap = false,
                )
            }
        }
        if (typing && mayType && state == TerminalState.Live) {
            if (sendFailed) {
                Text(
                    tr(R.string.android_terminal_sendFailed),
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth().padding(8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = input,
                    onValueChange = { input = it },
                    singleLine = true,
                    placeholder = { Text(tr(R.string.android_terminal_placeholder)) },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send, autoCorrectEnabled = false),
                    keyboardActions = KeyboardActions(onSend = { send(input + "\r"); input = "" }),
                    modifier = Modifier.weight(1f),
                )
                Button(onClick = { send(input + "\r"); input = "" }) { Text(tr(R.string.android_terminal_send)) }
                TextButton(onClick = { send("\u0003") }) { Text(tr(R.string.android_terminal_interrupt)) }
            }
        }
    }
}
