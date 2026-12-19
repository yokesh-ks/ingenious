package dev.ingenious.core

import java.io.IOException
import java.net.URLEncoder
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/** A chat in the host's list (`GET /api/chats`, #588). */
data class ChatSummary(
    val id: String,
    val title: String,
    val updatedAt: Long,
    val running: Boolean,
    val awaitingApproval: Boolean,
)

/** Why the host didn't do what the phone asked. */
sealed interface ChatFailure {
    data object Unreachable : ChatFailure

    /** The host hasn't allowed this phone to chat (401 or 403). */
    data object NotAllowed : ChatFailure

    /** The chat is gone (404). */
    data object Gone : ChatFailure

    /** Another error; `reason` is the host's own words when it gave them. */
    data class Refused(val status: Int, val reason: String?) : ChatFailure
}

/** A result or the reason there is none. */
sealed interface Outcome<out T> {
    data class Ok<T>(val value: T) : Outcome<T>
    data class Failed(val failure: ChatFailure) : Outcome<Nothing>
}

internal fun pathPart(text: String): String = URLEncoder.encode(text, "UTF-8").replace("+", "%20")

internal fun failureOf(response: HttpResponse): ChatFailure = when (response.status) {
    401, 403 -> ChatFailure.NotAllowed
    404 -> ChatFailure.Gone
    else -> {
        val body = runCatching { Json.parseToJsonElement(response.body) as? JsonObject }.getOrNull()
        val reason = (body?.get("error") as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }
        ChatFailure.Refused(response.status, reason)
    }
}

/** Sends a request and reads the answer, mapping errors to [ChatFailure]. */
internal suspend fun <T> ask(http: Http, request: HttpRequest, read: (String) -> T?): Outcome<T> {
    val response = try {
        http.send(request)
    } catch (_: IOException) {
        return Outcome.Failed(ChatFailure.Unreachable)
    }
    if (!response.ok) return Outcome.Failed(failureOf(response))
    val value = read(response.body) ?: return Outcome.Failed(ChatFailure.Refused(response.status, null))
    return Outcome.Ok(value)
}

private fun JsonObject.string(name: String) = (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull
private fun JsonObject.flag(name: String) = (this[name] as? JsonPrimitive)?.booleanOrNull ?: false

internal fun readChat(obj: JsonObject): ChatSummary? {
    val id = obj.string("id") ?: return null
    if (obj.flag("archived")) return null
    return ChatSummary(
        id = id,
        title = obj.string("title").orEmpty(),
        updatedAt = (obj["updated_at"] as? JsonPrimitive)?.longOrNull ?: 0,
        running = obj.flag("running"),
        awaitingApproval = obj.flag("awaiting_approval"),
    )
}

/** The host's chats, pinned ones first, leaving out archived ones. */
suspend fun listChats(http: Http, pairing: Pairing): Outcome<List<ChatSummary>> =
    ask(http, HttpRequest("GET", "${pairing.host}/api/chats", pairing.auth())) { body ->
        (runCatching { Json.parseToJsonElement(body) }.getOrNull() as? JsonArray)
            ?.mapNotNull { (it as? JsonObject)?.let(::readChat) }
    }

/** Starts a chat with the host's default model (`POST /api/chats`). */
suspend fun createChat(http: Http, pairing: Pairing): Outcome<ChatSummary> =
    ask(
        http,
        HttpRequest("POST", "${pairing.host}/api/chats", pairing.auth() + ("Content-Type" to "application/json"), "{}"),
    ) { body -> (runCatching { Json.parseToJsonElement(body) }.getOrNull() as? JsonObject)?.let(::readChat) }

/** Sends the user's message to a session; its run shows on the stream. */
suspend fun sendMessage(http: Http, pairing: Pairing, session: String, text: String): Outcome<Unit> =
    ask(
        http,
        HttpRequest(
            "POST",
            "${pairing.host}/api/sessions/${pathPart(session)}/agent-events/messages",
            pairing.auth() + ("Content-Type" to "application/json"),
            buildJsonObject { put("text", text) }.toString(),
        ),
    ) { }

/** How a chat's stream is doing. */
sealed interface Feed {
    data object Live : Feed

    /** The stream broke; it opens again after [retryInMs]. */
    data class Reconnecting(val attempt: Int, val retryInMs: Long) : Feed

    /** The chat is gone on the host. */
    data object Gone : Feed

    /** The host no longer lets this phone chat. */
    data object NotAllowed : Feed
}

/**
 * One open chat: its transcript, kept current from the session's agent
 * event stream, which replays the history first and resumes after the last
 * event when it breaks.
 */
class ChatSession(
    private val http: Http,
    private val pairing: Pairing,
    val id: String,
    private val backoff: Backoff = Backoff(),
    /** Where a message goes when the host can't be reached (#595); null sends or fails at once. */
    private val queue: OfflineQueue? = null,
) {
    private val current = MutableStateFlow(Transcript())
    val transcript: StateFlow<Transcript> = current
    private val feedState = MutableStateFlow<Feed>(Feed.Live)
    val feed: StateFlow<Feed> = feedState

    /** Follows the stream until the chat is gone or the caller is cancelled. */
    suspend fun run() {
        var attempt = 0
        while (true) {
            val parser = SseParser()
            var heard = false
            val end = http.stream(
                HttpRequest(
                    "GET",
                    "${pairing.host}/api/sessions/${pathPart(id)}/agent-events?after=${current.value.last}",
                    pairing.auth() + ("Accept" to "text/event-stream"),
                ),
            ) { chunk ->
                if (!heard) {
                    heard = true
                    attempt = 0
                    feedState.value = Feed.Live
                }
                for (sse in parser.push(chunk)) {
                    val event = AgentEvent.parse(sse.data) ?: continue
                    current.update { it.apply(event) }
                }
            }
            when (end) {
                is StreamEnd.Refused -> when (end.status) {
                    404 -> { feedState.value = Feed.Gone; return }
                    401, 403 -> { feedState.value = Feed.NotAllowed; return }
                }
                else -> Unit
            }
            attempt += 1
            val wait = backoff.delayFor(attempt)
            feedState.value = Feed.Reconnecting(attempt, wait)
            delay(wait)
        }
    }

    /**
     * Sends a message, showing it at once and taking it back if the host
     * refuses it. With a [queue], a message the host can't be reached for
     * is queued instead and the result is [Outcome.Ok].
     */
    suspend fun send(text: String): Outcome<Unit> {
        val message = text.trim()
        if (message.isEmpty()) return Outcome.Ok(Unit)
        current.update { it.sent(message) }
        val result = sendMessage(http, pairing, id, message)
        if (result is Outcome.Failed) {
            current.update { it.unsent(message) }
            if (result.failure == ChatFailure.Unreachable && queue != null) {
                queue.addMessage(id, message)
                return Outcome.Ok(Unit)
            }
        }
        return result
    }
}
