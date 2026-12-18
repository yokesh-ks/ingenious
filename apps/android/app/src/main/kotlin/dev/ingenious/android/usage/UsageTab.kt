package dev.ingenious.android.usage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.ingenious.android.AppContainer
import dev.ingenious.android.R
import dev.ingenious.android.approvals.relative
import dev.ingenious.android.chat.Centered
import dev.ingenious.android.ui.failureText
import dev.ingenious.android.ui.tr
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.Connection
import dev.ingenious.core.Outcome
import dev.ingenious.core.Tone
import dev.ingenious.core.UsageAccount
import dev.ingenious.core.UsageBalance
import dev.ingenious.core.UsageMeter
import dev.ingenious.core.WorstMeter
import dev.ingenious.core.listUsage
import dev.ingenious.core.refreshUsage
import dev.ingenious.core.tone
import dev.ingenious.core.worstMeter
import java.text.NumberFormat
import java.util.Currency
import kotlin.math.roundToInt

private sealed interface UsageState {
    data object Loading : UsageState
    data class Loaded(val accounts: List<UsageAccount>, val refreshing: Boolean) : UsageState
    data class Failed(val failure: ChatFailure) : UsageState
}

/**
 * The Usage tab (#593): each provider's meters and when they reset, with
 * the fullest meter picked out. Opening the tab shows what the host has,
 * then asks it to fetch fresh numbers.
 */
@Composable
fun UsageTab(container: AppContainer, connection: Connection) {
    var state by remember { mutableStateOf<UsageState>(UsageState.Loading) }
    var reload by remember { mutableIntStateOf(0) }

    LaunchedEffect(reload) {
        val pairing = connection.pairing
        val shown = (state as? UsageState.Loaded)?.accounts
        if (shown == null) {
            when (val cached = listUsage(container.http, pairing)) {
                is Outcome.Ok -> state = UsageState.Loaded(cached.value, refreshing = true)
                is Outcome.Failed -> {
                    state = UsageState.Failed(cached.failure)
                    return@LaunchedEffect
                }
            }
        } else {
            state = UsageState.Loaded(shown, refreshing = true)
        }
        state = when (val fresh = refreshUsage(container.http, pairing)) {
            is Outcome.Ok -> UsageState.Loaded(fresh.value, refreshing = false)
            // Keep the numbers already shown when only the refresh fails.
            is Outcome.Failed -> (state as? UsageState.Loaded)?.copy(refreshing = false)
                ?: UsageState.Failed(fresh.failure)
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                tr(R.string.android_tab_usage),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.weight(1f),
            )
            val busy = (state as? UsageState.Loaded)?.refreshing == true || state == UsageState.Loading
            TextButton(enabled = !busy, onClick = { reload += 1 }) {
                Text(if (busy) tr(R.string.android_usage_refreshing) else tr(R.string.android_chats_refresh))
            }
        }
        when (val s = state) {
            UsageState.Loading -> Centered(tr(R.string.android_usage_loading))
            is UsageState.Failed -> Centered(failureText(s.failure, connection.pairing.host))
            is UsageState.Loaded -> UsageList(s.accounts.filter { it.configured })
        }
    }
}

@Composable
private fun UsageList(accounts: List<UsageAccount>) {
    if (accounts.isEmpty()) {
        Centered(tr(R.string.android_usage_empty))
        return
    }
    val worst = worstMeter(accounts)
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { Summary(worst) }
        items(accounts, key = { "${it.provider}/${it.account}" }) { account ->
            AccountCard(account, worst)
        }
    }
}

@Composable
private fun Summary(worst: WorstMeter?) {
    val tone = worst?.tone ?: Tone.Fine
    Text(
        toneText(tone),
        style = MaterialTheme.typography.bodyLarge,
        color = toneColor(tone),
        modifier = Modifier.padding(horizontal = 16.dp),
    )
}

@Composable
private fun AccountCard(account: UsageAccount, worst: WorstMeter?) {
    Card(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(accountTitle(account), style = MaterialTheme.typography.titleMedium)
            account.meters.forEach { meter ->
                val highlighted = worst != null && worst.provider == account.provider &&
                    worst.account == account.account && worst.meter == meter
                MeterRow(meter, highlighted)
            }
            account.balances.forEach { BalanceRow(it) }
            if (account.meters.isEmpty() && account.balances.isEmpty() && account.lastError == null) {
                Text(tr(R.string.android_usage_noReport), style = MaterialTheme.typography.bodySmall)
            }
            account.lastError?.let {
                Text(
                    tr(R.string.android_usage_error, "error" to it),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
            account.fetchedAt?.let {
                Text(
                    tr(R.string.android_usage_fetched, "when" to relative(it)),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun MeterRow(meter: UsageMeter, highlighted: Boolean) {
    val tone = tone(meter.percent)
    val color = toneColor(tone)
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                meterName(meter.label),
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = if (highlighted) FontWeight.Bold else FontWeight.Normal,
                modifier = Modifier.weight(1f),
            )
            Text(
                tr(R.string.android_usage_percent, "percent" to meter.percent.roundToInt()),
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = if (highlighted) FontWeight.Bold else FontWeight.Normal,
                color = color,
            )
        }
        LinearProgressIndicator(
            progress = { (meter.percent / 100).toFloat() },
            color = color,
            modifier = Modifier.fillMaxWidth(),
        )
        if (highlighted) {
            Text(
                tr(R.string.android_usage_worst),
                style = MaterialTheme.typography.labelSmall,
                color = color,
            )
        }
        meter.resetsAt?.let {
            Text(
                tr(R.string.android_usage_resets, "when" to relative(it)),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun BalanceRow(balance: UsageBalance) {
    Row {
        Text(balanceName(balance.label), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
        Text(money(balance), style = MaterialTheme.typography.bodyMedium)
    }
}

private fun money(balance: UsageBalance): String {
    val format = NumberFormat.getCurrencyInstance()
    return runCatching {
        format.currency = Currency.getInstance(balance.currency)
        format.format(balance.amount)
    }.getOrElse { "${balance.amount} ${balance.currency}" }
}

@Composable
private fun accountTitle(account: UsageAccount): String =
    if (account.isDefaultAccount) {
        account.providerName
    } else {
        tr(R.string.android_usage_account_named, "provider" to account.providerName, "account" to account.account)
    }

@Composable
private fun toneColor(tone: Tone): Color = when (tone) {
    Tone.Fine -> MaterialTheme.colorScheme.primary
    Tone.Watch -> MaterialTheme.colorScheme.tertiary
    Tone.Near -> MaterialTheme.colorScheme.error
}

@Composable
private fun toneText(tone: Tone): String = when (tone) {
    Tone.Fine -> tr(R.string.android_usage_tone_fine)
    Tone.Watch -> tr(R.string.android_usage_tone_watch)
    Tone.Near -> tr(R.string.android_usage_tone_near)
}

/** The host's meter ids in words; a provider's own label is shown as it is. */
@Composable
private fun meterName(label: String): String = when (label) {
    "key_limit" -> tr(R.string.android_usage_meter_keyLimit)
    "token_pass" -> tr(R.string.android_usage_meter_tokenPass)
    else -> label
}

@Composable
private fun balanceName(label: String): String = when (label) {
    "spent" -> tr(R.string.android_usage_balance_spent)
    "spent_today" -> tr(R.string.android_usage_balance_spentToday)
    "spent_this_week" -> tr(R.string.android_usage_balance_spentThisWeek)
    "spent_this_month" -> tr(R.string.android_usage_balance_spentThisMonth)
    "remaining" -> tr(R.string.android_usage_balance_remaining)
    "balance" -> tr(R.string.android_usage_balance_balance)
    "granted" -> tr(R.string.android_usage_balance_granted)
    "topped_up" -> tr(R.string.android_usage_balance_toppedUp)
    "cash" -> tr(R.string.android_usage_balance_cash)
    "voucher" -> tr(R.string.android_usage_balance_voucher)
    else -> label
}
