package dev.ingenious.core

/** One Server-Sent Event. */
data class SseEvent(val id: String?, val event: String?, val data: String)

/**
 * Splits a Server-Sent Events stream into events (the host's agent event
 * stream, `docs/protocol/agent-events.md`). Comment lines, such as the
 * host's keep-alives, are dropped.
 */
class SseParser {
    private val buffer = StringBuilder()
    private var lastWasCr = false

    /** Feeds the next piece of the stream; returns the events it completes. */
    fun push(text: String): List<SseEvent> {
        for (c in text) {
            when {
                c == '\r' -> { buffer.append('\n'); lastWasCr = true }
                c == '\n' && lastWasCr -> lastWasCr = false
                else -> { buffer.append(c); lastWasCr = false }
            }
        }
        val events = mutableListOf<SseEvent>()
        while (true) {
            val end = buffer.indexOf("\n\n")
            if (end < 0) break
            val block = buffer.substring(0, end)
            buffer.delete(0, end + 2)
            parseBlock(block)?.let(events::add)
        }
        return events
    }

    private fun parseBlock(block: String): SseEvent? {
        val data = mutableListOf<String>()
        var id: String? = null
        var event: String? = null
        for (line in block.split('\n')) {
            if (line.isEmpty() || line.startsWith(":")) continue
            val colon = line.indexOf(':')
            val field = if (colon < 0) line else line.substring(0, colon)
            val value = if (colon < 0) "" else line.substring(colon + 1).removePrefix(" ")
            when (field) {
                "data" -> data += value
                "id" -> id = value
                "event" -> event = value
            }
        }
        if (data.isEmpty()) return null
        return SseEvent(id, event, data.joinToString("\n"))
    }
}
