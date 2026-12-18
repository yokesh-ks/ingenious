package dev.ingenious.core

import java.io.IOException
import kotlinx.coroutines.flow.Flow

/** One request to the host. */
data class HttpRequest(
    val method: String,
    val url: String,
    val headers: Map<String, String> = emptyMap(),
    val body: String? = null,
)

/** The host's answer: its status and body text. */
data class HttpResponse(val status: Int, val body: String) {
    val ok: Boolean get() = status in 200..299
}

/** How a streamed request ended (the agent event stream, #588). */
sealed interface StreamEnd {
    /** The host closed the stream, or the caller stopped reading. */
    data object Closed : StreamEnd

    /** The host answered with an error status instead of a stream. */
    data class Refused(val status: Int) : StreamEnd

    /** The connection broke. */
    data object Dropped : StreamEnd
}

/**
 * The transport the core talks to the host through. The app uses OkHttp;
 * tests use a fake.
 */
interface Http {
    /** Sends one request. Throws [IOException] when the host can't be reached. */
    suspend fun send(request: HttpRequest): HttpResponse

    /**
     * Opens a streamed response and hands each chunk of text to [onText] as
     * it arrives, until the stream ends.
     */
    suspend fun stream(request: HttpRequest, onText: suspend (String) -> Unit): StreamEnd

    /** A WebSocket's incoming text messages; sending is through the returned socket. */
    fun socket(request: HttpRequest): Socket
}

/** An open WebSocket. */
interface Socket {
    /** Text messages from the host, until it closes; binary frames come as [Frame.Bytes]. */
    val frames: Flow<Frame>

    /** Sends a text message; false when the socket is closed. */
    fun send(text: String): Boolean

    fun close()
}

sealed interface Frame {
    data class Text(val text: String) : Frame
    class Bytes(val bytes: ByteArray) : Frame
}

/** The headers every request from a paired phone carries. */
fun Pairing.auth(): Map<String, String> = mapOf("Authorization" to "Bearer $token")
