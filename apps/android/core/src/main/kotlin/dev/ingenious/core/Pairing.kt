package dev.ingenious.core

import java.io.IOException
import java.net.URI
import java.net.URLDecoder
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** What the phone keeps after pairing (docs/pairing.md). */
@Serializable
data class Pairing(
    val host: String,
    val deviceId: String,
    val token: String,
    val pairedAt: Long,
)

/** Why what was scanned or pasted isn't a pairing link. */
enum class LinkProblem { Empty, NotALink, Scheme, NoCode, NeedsHost }

sealed interface ParsedLink {
    data class Link(val host: String, val code: String) : ParsedLink
    data class Invalid(val problem: LinkProblem) : ParsedLink
}

/** Why pairing failed. */
sealed interface PairingFailure {
    data class Unreachable(val host: String) : PairingFailure
    data object WrongCode : PairingFailure
    data class Refused(val host: String, val status: Int) : PairingFailure
    data class BadAnswer(val host: String) : PairingFailure
}

sealed interface ClaimResult {
    data class Paired(val pairing: Pairing) : ClaimResult
    data class Failed(val failure: PairingFailure) : ClaimResult
}

object PairingLink {
    /**
     * Reads the pairing QR code or a pasted link, `http://host/pair?code=…`.
     * A code alone is refused: unlike the host's own browser, the phone
     * can't guess where the host is.
     */
    fun parse(input: String): ParsedLink {
        val text = input.trim()
        if (text.isEmpty()) return ParsedLink.Invalid(LinkProblem.Empty)
        if (!Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://").containsMatchIn(text)) {
            return ParsedLink.Invalid(
                if (Regex("^[A-Za-z0-9-]+$").matches(text)) LinkProblem.NeedsHost else LinkProblem.NotALink,
            )
        }
        val uri = try {
            URI(text)
        } catch (_: Exception) {
            return ParsedLink.Invalid(LinkProblem.NotALink)
        }
        val scheme = uri.scheme?.lowercase()
        if (scheme != "http" && scheme != "https") return ParsedLink.Invalid(LinkProblem.Scheme)
        val host = uri.host ?: return ParsedLink.Invalid(LinkProblem.NotALink)
        val code = query(uri.rawQuery)["code"]?.trim().orEmpty()
        if (code.isEmpty()) return ParsedLink.Invalid(LinkProblem.NoCode)
        val name = if (host.contains(':') && !host.startsWith("[")) "[$host]" else host
        val origin = if (uri.port >= 0) "$scheme://$name:${uri.port}" else "$scheme://$name"
        return ParsedLink.Link(origin, code)
    }

    private fun query(raw: String?): Map<String, String> =
        raw.orEmpty().split('&').filter { it.isNotEmpty() }.associate { part ->
            val name = part.substringBefore('=')
            val value = part.substringAfter('=', "")
            decode(name) to decode(value)
        }

    private fun decode(text: String): String = URLDecoder.decode(text, "UTF-8")
}

/** The name and platform the host lists the phone under. */
const val PLATFORM = "android"

/** Trades the pairing code for a device token (`POST /api/pairing/claim`). */
suspend fun claim(http: Http, link: ParsedLink.Link, name: String, now: Long): ClaimResult {
    val body = buildJsonObject {
        put("code", link.code)
        put("name", name)
        put("platform", PLATFORM)
    }
    val response = try {
        http.send(
            HttpRequest(
                method = "POST",
                url = "${link.host}/api/pairing/claim",
                headers = mapOf("Content-Type" to "application/json"),
                body = body.toString(),
            ),
        )
    } catch (_: IOException) {
        return ClaimResult.Failed(PairingFailure.Unreachable(link.host))
    }
    if (response.status == 403) return ClaimResult.Failed(PairingFailure.WrongCode)
    if (!response.ok) return ClaimResult.Failed(PairingFailure.Refused(link.host, response.status))
    val reply = runCatching { Json.parseToJsonElement(response.body) as? JsonObject }.getOrNull()
    val deviceId = (reply?.get("device_id") as? JsonPrimitive)?.takeIf { it.isString }?.content
    val token = (reply?.get("token") as? JsonPrimitive)?.takeIf { it.isString }?.content
    if (deviceId.isNullOrEmpty() || token.isNullOrEmpty()) {
        return ClaimResult.Failed(PairingFailure.BadAnswer(link.host))
    }
    return ClaimResult.Paired(Pairing(link.host, deviceId, token, now))
}
