package dev.ingenious.android

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import dev.ingenious.android.pair.PairScreen
import dev.ingenious.android.pair.PairViewModel
import dev.ingenious.android.ui.IngeniousTheme
import dev.ingenious.android.ui.tr
import dev.ingenious.core.Pairing

/**
 * The app's one activity. It is an AppCompatActivity so the language
 * chosen on the host can be applied per app (#653).
 */
class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = (application as IngeniousApp).container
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
                            else -> Paired(current, onForget = container.pairings::clear)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Paired(pairing: Pairing, onForget: () -> Unit) {
    Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(tr(R.string.android_home_pairedWith, "host" to pairing.host), style = MaterialTheme.typography.titleLarge)
        OutlinedButton(onClick = onForget) { Text(tr(R.string.android_home_forget)) }
    }
}
