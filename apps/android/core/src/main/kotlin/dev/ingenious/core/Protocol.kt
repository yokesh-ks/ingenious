package dev.ingenious.core

import java.io.IOException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** The protocol versions the phone speaks (apps/ui/crates/protocol). */
const val PROTOCOL_VERSION = 1
const val MIN_PROTOCOL_VERSION = 1

/** What the host may let a paired device do (docs/pairing.md). */
enum class Capability(val wire: String) {
    Chat("chat"),
    WorkbenchView("workbench_view"),
    WorkbenchControl("workbench_control"),
    Terminal("terminal"),
    FileOperations("file_operations"),
    BotApprovals("bot_approvals"),
    Usage("usage"),
    ;

    companion object {
        fun of(wire: String): Capability? = entries.firstOrNull { it.wire == wire }
    }
}

/** The capabilities the phone asks for; it has no file screens. */
val REQUESTED: Set<Capability> = Capability.entries.toSet() - Capability.FileOperations

/** The app's screens and what each needs from the host (#587). */
enum class Screen(val needs: Set<Capability>) {
    Chats(setOf(Capability.Chat)),
    Approvals(setOf(Capability.BotApprovals, Capability.Chat)),
    Sessions(setOf(Capability.WorkbenchView, Capability.Chat)),
    Inbox(setOf(Capability.BotApprovals)),
    Usage(setOf(Capability.Usage)),
}

/** The screens a grant opens, in the order the app shows them. */
fun Set<Capability>.screens(): List<Screen> = Screen.entries.filter { containsAll(it.needs) }

sealed interface Handshake {
    data class Connected(val granted: Set<Capability>, val version: Int) : Handshake

    /** The host no longer knows this phone: it was revoked or forgotten. */
    data object Revoked : Handshake

    data object Unreachable : Handshake

    /** The host and the phone share no protocol version. */
    data class Incompatible(val hostVersion: Int, val hostMinimum: Int) : Handshake

    /** The host answered with an error. */
    data class Refused(val status: Int) : Handshake
}

/** The newest version both sides speak, or null when they share none. */
fun negotiate(hostVersion: Int, hostMinimum: Int): Int? {
    val newest = minOf(hostVersion, PROTOCOL_VERSION)
    return newest.takeIf { it >= maxOf(hostMinimum, MIN_PROTOCOL_VERSION) }
}

/** Shakes hands with the host using the stored token (`POST /api/protocol/handshake`). */
suspend fun handshake(http: Http, pairing: Pairing): Handshake {
    val body = buildJsonObject {
        put("version", PROTOCOL_VERSION)
        put("min_version", MIN_PROTOCOL_VERSION)
        putJsonArray("capabilities") {}
        putJsonArray("requested") { REQUESTED.forEach { add(it.wire) } }
    }
    val response = try {
        http.send(
            HttpRequest(
                "POST",
                "${pairing.host}/api/protocol/handshake",
                pairing.auth() + ("Content-Type" to "application/json"),
                body.toString(),
            ),
        )
    } catch (_: IOException) {
        return Handshake.Unreachable
    }
    if (response.status == 401) return Handshake.Revoked
    if (!response.ok) return Handshake.Refused(response.status)
    val reply = runCatching { Json.parseToJsonElement(response.body) as? JsonObject }.getOrNull()
        ?: return Handshake.Refused(response.status)
    // From the host's own machine a token it doesn't know answers with no
    // device; that is a revoked phone too.
    val device = (reply["device_id"] as? JsonPrimitive)?.takeIf { it.isString }?.content
    if (device != pairing.deviceId) return Handshake.Revoked
    val host = reply["host"] as? JsonObject
    val hostVersion = (host?.get("version") as? JsonPrimitive)?.intOrNull ?: PROTOCOL_VERSION
    val hostMinimum = (host?.get("min_version") as? JsonPrimitive)?.intOrNull ?: MIN_PROTOCOL_VERSION
    val version = negotiate(hostVersion, hostMinimum) ?: return Handshake.Incompatible(hostVersion, hostMinimum)
    val granted = (reply["granted"] as? JsonArray).orEmpty()
        .mapNotNull { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content?.let(Capability::of) }
        .toSet()
    return Handshake.Connected(granted, version)
}

/** Reads the language chosen on the host; undefined (null result) when it didn't answer. */
suspend fun fetchHostLanguage(http: Http, pairing: Pairing): Result<String?> {
    val response = try {
        http.send(HttpRequest("GET", "${pairing.host}/api/settings/interface", pairing.auth()))
    } catch (e: IOException) {
        return Result.failure(e)
    }
    if (!response.ok) return Result.failure(IOException("status ${response.status}"))
    val preferences = runCatching { Json.parseToJsonElement(response.body) }.getOrNull()
    return Result.success(hostLanguage(preferences))
}
