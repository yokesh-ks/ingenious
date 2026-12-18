package dev.ingenious.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull

/** One limit on an account, filled to [percent] (0–100), as the host reports it. */
data class UsageMeter(
    /** The host's id for the meter, such as `key_limit`, or a provider's own label. */
    val label: String,
    val percent: Double,
    /** When the meter starts again, in Unix milliseconds, if the provider says. */
    val resetsAt: Long?,
)

/** An amount of money on an account, such as what is left on a key. */
data class UsageBalance(val label: String, val amount: Double, val currency: String)

/** One provider account from `GET /api/usage`. */
data class UsageAccount(
    val provider: String,
    val providerName: String,
    /** `default` for the provider's only account (the web UI's DEFAULT_ACCOUNT). */
    val account: String,
    val configured: Boolean,
    val meters: List<UsageMeter>,
    val balances: List<UsageBalance>,
    val lastError: String?,
    val fetchedAt: Long?,
) {
    val isDefaultAccount: Boolean get() = account == DEFAULT_ACCOUNT

    companion object {
        const val DEFAULT_ACCOUNT = "default"
    }
}

/** How close a meter is to its limit, with the same steps as the web UI. */
enum class Tone { Fine, Watch, Near }

fun tone(percent: Double): Tone = when {
    percent >= 90 -> Tone.Near
    percent >= 70 -> Tone.Watch
    else -> Tone.Fine
}

/** The fullest meter across every configured account, which the phone highlights. */
data class WorstMeter(val provider: String, val account: String, val meter: UsageMeter) {
    val tone: Tone get() = tone(meter.percent)
}

fun worstMeter(accounts: List<UsageAccount>): WorstMeter? =
    accounts.filter { it.configured }
        .flatMap { a -> a.meters.map { WorstMeter(a.provider, a.account, it) } }
        .maxByOrNull { it.meter.percent }

private fun JsonObject.text(name: String) =
    (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

private fun JsonObject.number(name: String) = (this[name] as? JsonPrimitive)?.doubleOrNull

internal fun readUsageAccount(obj: JsonObject): UsageAccount? {
    val provider = obj.text("provider") ?: return null
    val report = obj["report"] as? JsonObject
    val meters = (report?.get("meters") as? JsonArray).orEmpty().mapNotNull { e ->
        val m = e as? JsonObject ?: return@mapNotNull null
        val label = m.text("label") ?: return@mapNotNull null
        val percent = m.number("percent") ?: return@mapNotNull null
        UsageMeter(label, percent.coerceIn(0.0, 100.0), (m["resets_at"] as? JsonPrimitive)?.longOrNull)
    }
    val balances = (report?.get("balances") as? JsonArray).orEmpty().mapNotNull { e ->
        val b = e as? JsonObject ?: return@mapNotNull null
        val label = b.text("label") ?: return@mapNotNull null
        val amount = b.number("amount") ?: return@mapNotNull null
        UsageBalance(label, amount, b.text("currency") ?: "USD")
    }
    return UsageAccount(
        provider = provider,
        providerName = obj.text("provider_name") ?: provider,
        account = obj.text("account") ?: UsageAccount.DEFAULT_ACCOUNT,
        configured = (obj["configured"] as? JsonPrimitive)?.booleanOrNull ?: false,
        meters = meters,
        balances = balances,
        lastError = obj.text("last_error"),
        fetchedAt = (report?.get("fetched_at") as? JsonPrimitive)?.longOrNull,
    )
}

private fun readAccounts(body: String): List<UsageAccount>? =
    (runCatching { Json.parseToJsonElement(body) }.getOrNull() as? JsonArray)
        ?.mapNotNull { (it as? JsonObject)?.let(::readUsageAccount) }

/** The usage the host last fetched, without asking providers again. */
suspend fun listUsage(http: Http, pairing: Pairing): Outcome<List<UsageAccount>> =
    ask(http, HttpRequest("GET", "${pairing.host}/api/usage", pairing.auth()), ::readAccounts)

/** Asks the host to fetch every provider's usage now, then returns it. */
suspend fun refreshUsage(http: Http, pairing: Pairing): Outcome<List<UsageAccount>> =
    ask(http, HttpRequest("POST", "${pairing.host}/api/usage/refresh", pairing.auth()), ::readAccounts)
