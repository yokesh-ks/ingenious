package dev.ingenious.android.pair

import android.os.Build
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.ingenious.android.AppContainer
import dev.ingenious.core.ClaimResult
import dev.ingenious.core.LinkProblem
import dev.ingenious.core.PairingFailure
import dev.ingenious.core.PairingLink
import dev.ingenious.core.ParsedLink
import dev.ingenious.core.claim
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** Why pairing didn't work, for the screen to explain. */
sealed interface PairError {
    data class Link(val problem: LinkProblem) : PairError
    data class Claim(val failure: PairingFailure) : PairError
    data object Store : PairError
}

data class PairState(
    val input: String = "",
    val busy: Boolean = false,
    val error: PairError? = null,
)

class PairViewModel(private val container: AppContainer) : ViewModel() {
    private val state = MutableStateFlow(PairState())
    val ui: StateFlow<PairState> = state

    fun edit(text: String) {
        state.value = state.value.copy(input = text, error = null)
    }

    /** Pairs with what was scanned or typed; the store's change moves the app on. */
    fun submit(text: String = state.value.input) {
        if (state.value.busy) return
        when (val parsed = PairingLink.parse(text)) {
            is ParsedLink.Invalid -> state.value = state.value.copy(input = text, error = PairError.Link(parsed.problem))
            is ParsedLink.Link -> {
                state.value = state.value.copy(input = text, busy = true, error = null)
                viewModelScope.launch {
                    val error = when (val result = claim(container.http, parsed, deviceName(), System.currentTimeMillis())) {
                        is ClaimResult.Failed -> PairError.Claim(result.failure)
                        is ClaimResult.Paired -> if (container.pairings.save(result.pairing)) null else PairError.Store
                    }
                    state.value = state.value.copy(busy = false, error = error)
                }
            }
        }
    }

    /** The name the host lists the phone under in Settings → Pairing. */
    private fun deviceName(): String = Build.MODEL?.takeIf { it.isNotBlank() } ?: "Android"
}
