package dev.ingenious.core

import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

/** A session in a project or a chat, as the Sessions tab lists it (#590). */
data class SessionSummary(
    val id: String,
    /** The project's name; null for a chat. */
    val project: String?,
    val title: String,
    val updatedAt: Long,
    val running: Boolean,
    val awaitingApproval: Boolean,
)

private fun JsonObject.text(name: String) = (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

private fun readArray(body: String): List<JsonObject>? =
    (runCatching { Json.parseToJsonElement(body) }.getOrNull() as? JsonArray)?.mapNotNull { it as? JsonObject }

/** Running ones first, then those waiting on the user, then the newest. */
internal val sessionOrder: Comparator<SessionSummary> =
    compareByDescending<SessionSummary> { it.running }
        .thenByDescending { it.awaitingApproval }
        .thenByDescending { it.updatedAt }

/**
 * The sessions of the host's recent projects and its chats, running ones
 * first. A project whose sessions can't be read is left out rather than
 * failing the list.
 */
suspend fun listSessions(http: Http, pairing: Pairing, limit: Int = 50): Outcome<List<SessionSummary>> {
    val projects = when (val r = ask(http, HttpRequest("GET", "${pairing.host}/api/projects", pairing.auth()), ::readArray)) {
        is Outcome.Ok -> r.value
        is Outcome.Failed -> return r
    }
    val chats = when (val r = listChats(http, pairing)) {
        is Outcome.Ok -> r.value.map { SessionSummary(it.id, null, it.title, it.updatedAt, it.running, it.awaitingApproval) }
        is Outcome.Failed -> emptyList()
    }
    val inProjects = coroutineScope {
        projects.mapNotNull { p -> p.text("id")?.let { id -> id to p.text("name").orEmpty() } }
            .map { (id, name) ->
                async {
                    val url = "${pairing.host}/api/projects/${pathPart(id)}/sessions"
                    when (val r = ask(http, HttpRequest("GET", url, pairing.auth()), ::readArray)) {
                        is Outcome.Ok -> r.value.mapNotNull { s -> readChat(s)?.let { SessionSummary(it.id, name, it.title, it.updatedAt, it.running, it.awaitingApproval) } }
                        is Outcome.Failed -> emptyList()
                    }
                }
            }
            .awaitAll()
            .flatten()
    }
    return Outcome.Ok((inProjects + chats).sortedWith(sessionOrder).take(limit))
}

/** The `/ws` message that stops a session's run. */
internal fun interruptMessage(session: String): String =
    buildJsonObject {
        put("type", "interrupt")
        put("session_id", session)
    }.toString()

/**
 * Stops a session's run, over the host's socket as the app does. The run's
 * end shows on its event stream as `run_finished` with `interrupted`.
 * False when the message couldn't be queued.
 */
fun stopSession(http: Http, pairing: Pairing, session: String): Boolean {
    val socket = http.socket(HttpRequest("GET", "${pairing.host}/ws", pairing.auth()))
    val sent = socket.send(interruptMessage(session))
    // Closing sends what was queued first.
    socket.close()
    return sent
}
