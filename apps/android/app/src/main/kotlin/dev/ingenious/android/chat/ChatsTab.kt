package dev.ingenious.android.chat

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.ChatSummary
import dev.ingenious.core.Connection
import dev.ingenious.core.Outcome
import dev.ingenious.core.createChat
import dev.ingenious.core.listChats
import kotlinx.coroutines.launch

/** The Chats tab (#588): the host's chats, and one open chat at a time. */
@Composable
fun ChatsTab(container: AppContainer, connection: Connection) {
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    val current = open
    if (current == null) {
        ChatList(container, connection, onOpen = { open = it })
    } else {
        BackHandler { open = null }
        ChatView(container, connection, current, onBack = { open = null })
    }
}

private sealed interface ListState {
    data object Loading : ListState
    data class Loaded(val chats: List<ChatSummary>) : ListState
    data class Failed(val failure: ChatFailure) : ListState
}

@Composable
private fun ChatList(container: AppContainer, connection: Connection, onOpen: (String) -> Unit) {
    val host = connection.pairing.host
    var state by remember { mutableStateOf<ListState>(ListState.Loading) }
    var reload by remember { mutableIntStateOf(0) }
    var starting by remember { mutableStateOf(false) }
    var startFailure by remember { mutableStateOf<ChatFailure?>(null) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(reload) {
        state = when (val result = listChats(container.http, connection.pairing)) {
            is Outcome.Ok -> ListState.Loaded(result.value)
            is Outcome.Failed -> ListState.Failed(result.failure)
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr(R.string.android_tab_chats), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            TextButton(onClick = { reload += 1 }) { Text(tr(R.string.android_chats_refresh)) }
            Button(
                enabled = !starting,
                onClick = {
                    starting = true
                    startFailure = null
                    scope.launch {
                        when (val result = createChat(container.http, connection.pairing)) {
                            is Outcome.Ok -> onOpen(result.value.id)
                            is Outcome.Failed -> startFailure = result.failure
                        }
                        starting = false
                    }
                },
            ) { Text(tr(R.string.android_chats_new)) }
        }
        startFailure?.let {
            Text(
                failureText(it, host),
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        when (val s = state) {
            ListState.Loading -> Centered(tr(R.string.android_chats_loading))
            is ListState.Failed -> Centered(failureText(s.failure, host))
            is ListState.Loaded -> if (s.chats.isEmpty()) {
                Centered(tr(R.string.android_chats_empty))
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    items(s.chats, key = { it.id }) { chat ->
                        ChatRow(chat, onClick = { onOpen(chat.id) })
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

@Composable
private fun ChatRow(chat: ChatSummary, onClick: () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        Text(chat.title.ifBlank { tr(R.string.android_chats_untitled) }, style = MaterialTheme.typography.bodyLarge)
        val note = when {
            chat.awaitingApproval -> tr(R.string.android_chats_waiting)
            chat.running -> tr(R.string.android_chats_running)
            else -> null
        }
        if (note != null) {
            Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
        }
    }
}

@Composable
internal fun Centered(text: String) {
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Text(text, style = MaterialTheme.typography.bodyMedium)
    }
}
