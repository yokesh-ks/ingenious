package dev.ingenious.android

import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import dev.ingenious.android.home.HomeScreen
import dev.ingenious.android.notify.inboxItem
import dev.ingenious.android.pair.PairScreen
import dev.ingenious.android.pair.PairViewModel
import dev.ingenious.android.ui.IngeniousTheme

/**
 * The app's one activity. It is an AppCompatActivity so the language
 * chosen on the host can be applied per app (#653).
 */
class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = (application as IngeniousApp).container
        intent?.inboxItem()?.let { container.opening.value = it }
        setContent {
            IngeniousTheme {
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background,
                ) {
                    val pairing by container.pairings.pairing.collectAsStateWithLifecycle()
                    Column(Modifier.safeDrawingPadding()) {
                        when (val current = pairing) {
                            null -> PairScreen(
                                viewModel(factory = viewModelFactory { initializer { PairViewModel(container) } }),
                            )
                            else -> HomeScreen(container, current)
                        }
                    }
                }
            }
        }
    }

    /** A notification tapped while the app is open opens its inbox event (#592). */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.inboxItem()?.let { (application as IngeniousApp).container.opening.value = it }
    }
}
