package dev.ingenious.android

import android.app.Application
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ProcessLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import dev.ingenious.android.data.OkHttpTransport
import dev.ingenious.android.data.PairingStore
import dev.ingenious.android.data.QueuePrefs
import dev.ingenious.android.notify.InboxWorker
import dev.ingenious.core.Connection
import dev.ingenious.core.Http
import dev.ingenious.core.InboxItem
import dev.ingenious.core.Link
import dev.ingenious.core.OfflineQueue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/** Builds the app's long-lived objects once (ADR 0033: no DI framework). */
class AppContainer(app: Application) {
    val scope: CoroutineScope = MainScope()
    val http: Http = OkHttpTransport()
    val pairings = PairingStore(app)

    private val live = MutableStateFlow<Connection?>(null)

    /**
     * The connection to the paired host while the app is on screen (#587),
     * or null before pairing.
     */
    val connection: StateFlow<Connection?> = live

    /** An inbox event a notification asked to open (#592), until the Inbox tab takes it. */
    val opening = MutableStateFlow<InboxItem?>(null)

    /** Messages and approval answers waiting for the host (#595). */
    val queue = OfflineQueue(QueuePrefs(app))

    init {
        // Inbox notifications poll in the background while a host is paired (#592).
        scope.launch {
            pairings.pairing.collect { pairing ->
                if (pairing == null) {
                    InboxWorker.cancel(app)
                    queue.clear()
                } else {
                    InboxWorker.schedule(app)
                }
            }
        }
        scope.launch {
            ProcessLifecycleOwner.get().lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                pairings.pairing.collectLatest { pairing ->
                    if (pairing == null) {
                        live.value = null
                        return@collectLatest
                    }
                    val connection = Connection(http, pairing, onLanguage = { code -> AppLanguage.follow(code) })
                    live.value = connection
                    // Send what was queued each time the host is reachable again, or
                    // as soon as something is queued while it is.
                    val flushing = launch {
                        combine(connection.state, queue.items) { link, items ->
                            link is Link.Connected && items.isNotEmpty()
                        }
                            .collect { ready -> if (ready) queue.flush(http, pairing) }
                    }
                    try {
                        connection.run()
                    } finally {
                        flushing.cancel()
                    }
                }
            }
        }
    }
}

class IngeniousApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
    }
}
