package dev.ingenious.android

import android.app.Application
import dev.ingenious.android.data.OkHttpTransport
import dev.ingenious.android.data.PairingStore
import dev.ingenious.core.Http

/** Builds the app's long-lived objects once (ADR 0033: no DI framework). */
class AppContainer(app: Application) {
    val http: Http = OkHttpTransport()
    val pairings = PairingStore(app)
}

class IngeniousApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
    }
}
