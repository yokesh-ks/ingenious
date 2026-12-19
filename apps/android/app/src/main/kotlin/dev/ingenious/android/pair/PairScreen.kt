package dev.ingenious.android.pair

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.activity.compose.rememberLauncherForActivityResult
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import dev.ingenious.android.R
import dev.ingenious.android.ui.tr
import dev.ingenious.core.LinkProblem
import dev.ingenious.core.PairingFailure

/** Scan the host's QR code or paste its link (#586). */
@Composable
fun PairScreen(model: PairViewModel) {
    val state by model.ui.collectAsStateWithLifecycle()
    val prompt = tr(R.string.android_pair_scanPrompt)
    val scanner = rememberLauncherForActivityResult(ScanContract()) { result ->
        result.contents?.let(model::submit)
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(tr(R.string.android_pair_title), style = MaterialTheme.typography.headlineMedium)
        Text(tr(R.string.android_pair_intro), style = MaterialTheme.typography.bodyLarge)
        Button(
            onClick = {
                scanner.launch(
                    ScanOptions()
                        .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                        .setPrompt(prompt)
                        .setBeepEnabled(false)
                        .setOrientationLocked(false),
                )
            },
            enabled = !state.busy,
            modifier = Modifier.fillMaxWidth(),
        ) { Text(tr(R.string.android_pair_scan)) }
        OutlinedTextField(
            value = state.input,
            onValueChange = model::edit,
            label = { Text(tr(R.string.android_pair_linkLabel)) },
            singleLine = true,
            enabled = !state.busy,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { model.submit() }),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedButton(
            onClick = { model.submit() },
            enabled = !state.busy,
            modifier = Modifier.fillMaxWidth(),
        ) { Text(tr(R.string.android_pair_submit)) }
        if (state.busy) {
            CircularProgressIndicator()
            Text(tr(R.string.android_pair_pairing))
        }
        state.error?.let { error ->
            Text(
                errorText(error),
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}

@Composable
private fun errorText(error: PairError): String = when (error) {
    is PairError.Link -> when (error.problem) {
        LinkProblem.Empty -> tr(R.string.android_pair_empty)
        LinkProblem.NotALink -> tr(R.string.android_pair_notALink)
        LinkProblem.Scheme -> tr(R.string.android_pair_scheme)
        LinkProblem.NoCode -> tr(R.string.android_pair_noCode)
        LinkProblem.NeedsHost -> tr(R.string.android_pair_needsHost)
    }
    is PairError.Claim -> when (val failure = error.failure) {
        is PairingFailure.Unreachable -> tr(R.string.android_pair_unreachable, "host" to failure.host)
        PairingFailure.WrongCode -> tr(R.string.android_pair_wrongCode)
        is PairingFailure.Refused -> tr(R.string.android_pair_refused, "host" to failure.host, "status" to failure.status)
        is PairingFailure.BadAnswer -> tr(R.string.android_pair_badAnswer, "host" to failure.host)
    }
    PairError.Store -> tr(R.string.android_pair_storeFailed)
}
