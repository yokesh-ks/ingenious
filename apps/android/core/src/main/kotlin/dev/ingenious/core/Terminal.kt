package dev.ingenious.core

import java.nio.ByteBuffer
import java.nio.CharBuffer
import java.nio.charset.CodingErrorAction
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

/**
 * A session's terminal output as plain lines (#594). It understands
 * enough of a terminal's control codes to show a shell's output as text:
 * new lines, carriage returns and backspaces move the cursor, line and
 * screen erases clear text, and colours and other escape codes are dropped.
 * Only the last [maxLines] lines are kept, so long output stays scrollable
 * without growing without bound.
 */
class TerminalBuffer(private val maxLines: Int = 2000) {
    private val lines = ArrayDeque<StringBuilder>().apply { add(StringBuilder()) }
    private var column = 0
    private var state = State.Text
    private val params = StringBuilder()
    private val decoder = Charsets.UTF_8.newDecoder()
        .onMalformedInput(CodingErrorAction.REPLACE)
        .onUnmappableCharacter(CodingErrorAction.REPLACE)
    private var pending = ByteArray(0)

    private enum class State { Text, Escape, Csi, Osc, OscEscape }

    /** The lines, oldest first. */
    val text: List<String> get() = lines.map { it.toString() }

    /** Adds output bytes; a character split across two calls is joined. */
    fun feed(bytes: ByteArray) {
        val input = ByteBuffer.wrap(pending + bytes)
        val out = CharBuffer.allocate(input.remaining() + 1)
        decoder.decode(input, out, false)
        pending = ByteArray(input.remaining()).also { input.get(it) }
        out.flip()
        while (out.hasRemaining()) take(out.get())
    }

    private fun take(c: Char) {
        when (state) {
            State.Text -> text(c)
            State.Escape -> state = when (c) {
                '[' -> State.Csi.also { params.setLength(0) }
                ']' -> State.Osc
                else -> State.Text
            }
            State.Csi -> if (c in '\u0040'..'\u007e') {
                csi(c, params.toString())
                state = State.Text
            } else {
                params.append(c)
            }
            // A title or link sequence ends at BEL or ESC \.
            State.Osc -> state = when (c) {
                '\u0007' -> State.Text
                '\u001b' -> State.OscEscape
                else -> State.Osc
            }
            State.OscEscape -> state = State.Text
        }
    }

    private fun text(c: Char) {
        val line = lines.last()
        when (c) {
            '\u001b' -> state = State.Escape
            '\n' -> newLine()
            '\r' -> column = 0
            '\b' -> column = (column - 1).coerceAtLeast(0)
            '\t' -> column = (column / 8 + 1) * 8
            else -> if (c >= ' ') {
                while (line.length < column) line.append(' ')
                if (column < line.length) line.setCharAt(column, c) else line.append(c)
                column += 1
            }
        }
    }

    private fun newLine() {
        lines.addLast(StringBuilder())
        column = 0
        while (lines.size > maxLines) lines.removeFirst()
    }

    private fun csi(command: Char, params: String) {
        val first = params.trimStart('?').split(';').firstOrNull()?.toIntOrNull()
        val line = lines.last()
        when (command) {
            'K' -> when (first ?: 0) {
                0 -> if (column < line.length) line.setLength(column)
                1 -> for (i in 0 until minOf(column + 1, line.length)) line.setCharAt(i, ' ')
                2 -> line.setLength(0)
            }
            'J' -> if ((first ?: 0) >= 2) {
                lines.clear()
                lines.add(StringBuilder())
                column = 0
            }
            'C' -> column += (first ?: 1).coerceAtLeast(1)
            'D' -> column = (column - (first ?: 1).coerceAtLeast(1)).coerceAtLeast(0)
            'G' -> column = ((first ?: 1) - 1).coerceAtLeast(0)
            // Colours, cursor moves between rows and modes don't change the text shown.
            else -> Unit
        }
    }
}

/** The address of a session's terminal socket. */
fun terminalUrl(pairing: Pairing, session: String): String =
    "${pairing.host}/api/sessions/${pathPart(session)}/terminal"

/** The message that types [data] into the shell. */
fun terminalInput(data: String): String = buildJsonObject {
    put("type", "input")
    put("data", data)
}.toString()

/** True for the host's notice that the shell exited. */
fun isTerminalExit(text: String): Boolean {
    val obj = runCatching { Json.parseToJsonElement(text) }.getOrNull() as? JsonObject ?: return false
    return (obj["type"] as? JsonPrimitive)?.contentOrNull == "exit"
}

/** How a terminal connection ended. */
enum class TerminalEnd {
    /** The shell exited; opening it again starts a new one. */
    Exited,

    /** The socket closed or the host refused it; the shell may still be running. */
    Closed,
}

/**
 * One connection to a session's terminal. The host replays what the
 * terminal already printed, then streams new output. The phone never
 * resizes the terminal, since the computer may be showing it too.
 */
class TerminalConnection(http: Http, pairing: Pairing, session: String, val buffer: TerminalBuffer = TerminalBuffer()) {
    private val socket = http.socket(HttpRequest("GET", terminalUrl(pairing, session), pairing.auth()))

    /** Reads output into [buffer], calling [onOutput] after each frame, until the socket ends. */
    suspend fun run(onOutput: () -> Unit): TerminalEnd {
        var end = TerminalEnd.Closed
        socket.frames.collect { frame ->
            when (frame) {
                is Frame.Bytes -> {
                    buffer.feed(frame.bytes)
                    onOutput()
                }
                is Frame.Text -> if (isTerminalExit(frame.text)) end = TerminalEnd.Exited
            }
        }
        return end
    }

    /** Types [data] into the shell; false when the socket has closed. */
    fun send(data: String): Boolean = socket.send(terminalInput(data))

    fun close() = socket.close()
}
