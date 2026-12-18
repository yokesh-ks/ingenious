package dev.ingenious.android

import android.app.Application
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ProcessLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import dev.ingenious.android.data.OkHttpTransport
import dev.ingenious.android.data.PairingStore
import dev.ingenious.core.Connection
import dev.ingenious.core.Http
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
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

    init {
        scope.launch {
            ProcessLifecycleOwner.get().lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                pairings.pairing.collectLatest { pairing ->
                    if (pairing == null) {
                        live.value = null
                        return@collectLatest
                    }
                    val connection = Connection(http, pairing, onLanguage = { code -> AppLanguage.follow(code) })
                    live.value = connection
                    connection.run()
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
