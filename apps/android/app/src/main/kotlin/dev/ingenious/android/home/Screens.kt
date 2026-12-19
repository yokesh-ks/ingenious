package dev.ingenious.android.home

import androidx.compose.runtime.Composable
import dev.ingenious.android.AppContainer
import dev.ingenious.android.approvals.ApprovalsTab
import dev.ingenious.android.chat.ChatsTab
import dev.ingenious.android.inbox.InboxTab
import dev.ingenious.android.sessions.SessionsTab
import dev.ingenious.android.usage.UsageTab
import dev.ingenious.core.Connection
import dev.ingenious.core.Screen

/** The screens built so far; the others join as their stories land. */
internal val implemented: Set<Screen> =
    setOf(Screen.Chats, Screen.Approvals, Screen.Sessions, Screen.Inbox, Screen.Usage)


/** One tab's content; [open] switches to another tab. */
@Composable
internal fun ScreenContent(screen: Screen, container: AppContainer, connection: Connection, open: (Screen) -> Unit) {
    when (screen) {
        Screen.Chats -> ChatsTab(container, connection)
        Screen.Approvals -> ApprovalsTab(container, connection)
        Screen.Sessions -> SessionsTab(container, connection)
        Screen.Inbox -> InboxTab(container, connection, open)
        Screen.Usage -> UsageTab(container, connection)
    }
}
