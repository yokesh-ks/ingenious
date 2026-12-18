package dev.ingenious.android.approvals

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import dev.ingenious.android.R
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ApprovalRequest
import dev.ingenious.core.Decision

/** What the agent wants to do, with approve and deny (#589). */
@Composable
fun ApprovalCard(request: ApprovalRequest, busy: Boolean, onAnswer: (Decision) -> Unit, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.surfaceContainer, RoundedCornerShape(12.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(kindText(request.kind), style = MaterialTheme.typography.titleSmall)
        request.command?.let { Code(it) }
        request.path?.let { Text(it, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace) }
        request.diff?.let { Code(it, tall = true) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !busy, onClick = { onAnswer(Decision.Approve) }) { Text(tr(R.string.android_approvals_approve)) }
            OutlinedButton(enabled = !busy, onClick = { onAnswer(Decision.Deny) }) { Text(tr(R.string.android_approvals_deny)) }
        }
    }
}

@Composable
private fun Code(text: String, tall: Boolean = false) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        fontFamily = FontFamily.Monospace,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = if (tall) 280.dp else 120.dp)
            .background(MaterialTheme.colorScheme.surface, RoundedCornerShape(8.dp))
            .verticalScroll(rememberScrollState())
            .horizontalScroll(rememberScrollState())
            .padding(8.dp),
    )
}

@Composable
private fun kindText(kind: String): String = when (kind) {
    "command" -> tr(R.string.android_approvals_kind_command)
    "edit" -> tr(R.string.android_approvals_kind_edit)
    "skill" -> tr(R.string.android_approvals_kind_skill)
    "browser_tab" -> tr(R.string.android_approvals_kind_browserTab)
    "web_fetch" -> tr(R.string.android_approvals_kind_webFetch)
    else -> tr(R.string.android_approvals_kind_other)
}
