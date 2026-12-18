package dev.ingenious.android.home

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Email
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.queue.QueueNotices
import dev.ingenious.android.ui.tr
import dev.ingenious.core.Capability
import dev.ingenious.core.Link
import dev.ingenious.core.Pairing
import dev.ingenious.core.Screen
import kotlinx.coroutines.flow.MutableStateFlow

/**
 * The paired app: the connection's state on top, and a tab for each
 * screen the host's grant opens (#587).
 */
@Composable
fun HomeScreen(container: AppContainer, pairing: Pairing) {
    val connection by container.connection.collectAsStateWithLifecycle()
    val linkFlow = remember(connection) { connection?.state ?: MutableStateFlow(Link.Connecting) }
    val link by linkFlow.collectAsStateWithLifecycle()
    val screens = (link as? Link.Connected)?.screens.orEmpty().filter { it in implemented }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val current = screens.firstOrNull { it.name == selected }
    val opening by container.opening.collectAsStateWithLifecycle()
    LaunchedEffect(opening, screens) {
        if (opening != null && Screen.Inbox in screens) selected = Screen.Inbox.name
    }
    AskForNotifications(enabled = Screen.Inbox in screens)

    Scaffold(
        topBar = {
            StatusBar(
                link = link,
                host = pairing.host,
                onRetry = { connection?.retryNow() },
                onPairAgain = container.pairings::clear,
            )
        },
        bottomBar = {
            if (screens.isNotEmpty()) {
                NavigationBar {
                    NavigationBarItem(
                        selected = current == null,
                        onClick = { selected = null },
                        icon = { Icon(Icons.Filled.Home, contentDescription = null) },
                        label = { Text(tr(R.string.android_overview_tab)) },
                    )
                    for (screen in screens) {
                        NavigationBarItem(
                            selected = current == screen,
                            onClick = { selected = screen.name },
                            icon = { Icon(screen.icon(), contentDescription = null) },
                            label = { Text(tabLabel(screen)) },
                        )
                    }
                }
            }
        },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            QueueNotices(container.queue)
            if (current == null || connection == null) {
                Overview(pairing, link, onForget = container.pairings::clear)
            } else {
                ScreenContent(current, container, connection!!, open = { screen -> if (screen in screens) selected = screen.name })
            }
        }
    }
}

@Composable
private fun StatusBar(link: Link, host: String, onRetry: () -> Unit, onPairAgain: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val (background, text) = when (link) {
        is Link.Connected -> colors.surfaceContainer to tr(R.string.android_status_connected, "host" to host)
        Link.Connecting -> colors.surfaceContainer to tr(R.string.android_status_connecting, "host" to host)
        is Link.Waiting -> {
            val seconds = (link.retryInMs + 999) / 1000
            colors.secondaryContainer to if (link.status == null) {
                tr(R.string.android_status_waiting, "host" to host, "seconds" to seconds)
            } else {
                tr(R.string.android_status_refused, "host" to host, "status" to link.status, "seconds" to seconds)
            }
        }
        Link.Revoked -> colors.errorContainer to tr(R.string.android_status_revoked, "host" to host)
        is Link.Incompatible -> colors.errorContainer to tr(R.string.android_status_incompatible, "host" to host)
    }
    Surface(color = background, modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier
                    .weight(1f)
                    .semantics { liveRegion = LiveRegionMode.Polite },
            )
            when (link) {
                is Link.Waiting, is Link.Incompatible -> TextButton(onClick = onRetry) {
                    Text(tr(R.string.android_status_retry))
                }
                Link.Revoked -> TextButton(onClick = onPairAgain) { Text(tr(R.string.android_status_pairAgain)) }
                else -> Unit
            }
        }
    }
}

/** The paired host, what it lets this phone do, and forgetting it. */
@Composable
private fun Overview(pairing: Pairing, link: Link, onForget: () -> Unit) {
    val granted = (link as? Link.Connected)?.granted
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(tr(R.string.android_home_pairedWith, "host" to pairing.host), style = MaterialTheme.typography.titleLarge)
        if (granted != null) {
            Text(tr(R.string.android_overview_granted), style = MaterialTheme.typography.titleMedium)
            if (granted.isEmpty()) {
                Text(tr(R.string.android_overview_none))
            } else {
                for (capability in Capability.entries.filter { it in granted }) {
                    Text("• " + capabilityName(capability))
                }
            }
        }
        val context = LocalContext.current
        OutlinedButton(
            onClick = {
                context.startActivity(
                    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName),
                )
            },
        ) { Text(tr(R.string.android_notify_settings)) }
        OutlinedButton(onClick = onForget) { Text(tr(R.string.android_home_forget)) }
    }
}

/**
 * Asks once for permission to post notifications (Android 13 and newer)
 * when the host lets this phone read its inbox (#592).
 */
@Composable
private fun AskForNotifications(enabled: Boolean) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    val context = LocalContext.current
    var asked by rememberSaveable { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    LaunchedEffect(enabled) {
        val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        if (enabled && !granted && !asked) {
            asked = true
            launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}

@Composable
private fun capabilityName(capability: Capability): String = when (capability) {
    Capability.Chat -> tr(R.string.android_capability_chat)
    Capability.WorkbenchView -> tr(R.string.android_capability_workbenchView)
    Capability.WorkbenchControl -> tr(R.string.android_capability_workbenchControl)
    Capability.Terminal -> tr(R.string.android_capability_terminal)
    Capability.FileOperations -> tr(R.string.android_capability_fileOperations)
    Capability.BotApprovals -> tr(R.string.android_capability_botApprovals)
    Capability.Usage -> tr(R.string.android_capability_usage)
}

@Composable
private fun tabLabel(screen: Screen): String = when (screen) {
    Screen.Chats -> tr(R.string.android_tab_chats)
    Screen.Approvals -> tr(R.string.android_tab_approvals)
    Screen.Sessions -> tr(R.string.android_tab_sessions)
    Screen.Inbox -> tr(R.string.android_tab_inbox)
    Screen.Usage -> tr(R.string.android_tab_usage)
}

private fun Screen.icon(): ImageVector = when (this) {
    Screen.Chats -> Icons.Filled.Email
    Screen.Approvals -> Icons.Filled.CheckCircle
    Screen.Sessions -> Icons.Filled.PlayArrow
    Screen.Inbox -> Icons.Filled.Notifications
    Screen.Usage -> Icons.Filled.Info
}
