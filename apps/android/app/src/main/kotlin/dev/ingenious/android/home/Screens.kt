package dev.ingenious.android.home

import androidx.compose.runtime.Composable
import dev.ingenious.android.AppContainer
import dev.ingenious.android.chat.ChatsTab
import dev.ingenious.core.Connection
import dev.ingenious.core.Screen

/** The screens built so far; the others join as their stories land. */
internal val implemented: Set<Screen> = setOf(Screen.Chats)

/** One tab's content. */
@Composable
internal fun ScreenContent(screen: Screen, container: AppContainer, connection: Connection) {
    when (screen) {
        Screen.Chats -> ChatsTab(container, connection)
        Screen.Approvals, Screen.Sessions, Screen.Inbox, Screen.Usage -> Unit
    }
}
