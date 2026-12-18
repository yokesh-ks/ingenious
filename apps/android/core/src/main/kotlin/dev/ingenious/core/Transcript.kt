package dev.ingenious.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull

/**
 * One event from a session's agent event stream, as the phone reads it.
 * `fields` keeps the whole object; event types and fields it doesn't know
 * are ignored, as the protocol asks.
 */
data class AgentEvent(val seq: Long, val type: String, val fields: JsonObject) {
    fun text(name: String): String? = (fields[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

    companion object {
        /** Reads one event's JSON; null when it isn't one, or speaks another major version. */
        fun parse(data: String): AgentEvent? {
            val obj = runCatching { Json.parseToJsonElement(data) as? JsonObject }.getOrNull() ?: return null
            val version = (obj["v"] as? JsonPrimitive)?.contentOrNull
            if (version != null && version.substringBefore('.') != "1") return null
            val seq = (obj["seq"] as? JsonPrimitive)?.longOrNull ?: return null
            val type = (obj["type"] as? JsonPrimitive)?.contentOrNull ?: return null
            return AgentEvent(seq, type, obj)
        }
    }
}

/** A tool call the run waits on the user to approve (#589). */
data class ApprovalRequest(
    val callId: String,
    val kind: String,
    val command: String?,
    val path: String?,
    val diff: String?,
)

/** One line of a chat. */
sealed interface Entry {
    data class User(val text: String, val pending: Boolean = false) : Entry
    data class Assistant(val text: String) : Entry

    /** The run stopped to ask before a tool call. */
    data class Waiting(val callId: String) : Entry

    /** The run was stopped. */
    data object Stopped : Entry

    /** The run failed, with the host's reason when it gave one. */
    data class Failed(val reason: String?) : Entry

    /** Something failed outside a run. */
    data class Problem(val message: String?) : Entry
}

/** A chat as built from its events. */
data class Transcript(
    val entries: List<Entry> = emptyList(),
    val running: Boolean = false,
    /** The last sequence number seen, to resume the stream after. */
    val last: Long = 0,
    /** Approvals the run waits on, by call. */
    val approvals: Map<String, ApprovalRequest> = emptyMap(),
    /** Text streamed for the current step, so a completed step isn't added twice. */
    private val streamed: Boolean = false,
) {
    /** Shows a message the user just sent, until its run starts. */
    fun sent(text: String): Transcript = copy(entries = entries + Entry.User(text, pending = true))

    /** Takes back a sent message the host refused. */
    fun unsent(text: String): Transcript {
        val index = entries.indexOfLast { it is Entry.User && it.pending && it.text == text }
        if (index < 0) return this
        return copy(entries = entries.filterIndexed { i, _ -> i != index })
    }

    fun apply(event: AgentEvent): Transcript {
        if (event.seq <= last) return this
        val t = copy(last = event.seq)
        return when (event.type) {
            "run_started" -> {
                val message = event.text("message")
                var list = t.entries
                if (message != null) {
                    val pending = list.indexOfFirst { it is Entry.User && it.pending && it.text == message }
                    list = if (pending >= 0) {
                        list.mapIndexed { i, e -> if (i == pending) Entry.User(message) else e }
                    } else {
                        list + Entry.User(message)
                    }
                }
                t.copy(entries = list, running = true, streamed = false)
            }
            "text_delta" -> event.text("text")?.let { t.copy(entries = t.entries.appendReply(it), streamed = true) } ?: t
            "message_completed" -> {
                // Replayed history has the whole step and no pieces.
                val text = event.text("text")
                if (t.streamed || text.isNullOrEmpty()) {
                    t.copy(streamed = false)
                } else {
                    t.copy(entries = t.entries.appendReply(text, "\n\n"), streamed = false)
                }
            }
            "approval_requested" -> {
                val callId = event.text("call_id") ?: return t
                val request = ApprovalRequest(
                    callId = callId,
                    kind = event.text("kind") ?: "command",
                    command = event.text("command"),
                    path = event.text("path"),
                    diff = event.text("diff"),
                )
                t.copy(entries = t.entries + Entry.Waiting(callId), approvals = t.approvals + (callId to request))
            }
            "approval_resolved" -> event.text("call_id")?.let { t.copy(approvals = t.approvals - it) } ?: t
            "run_finished" -> {
                val reason = event.fields["reason"] as? JsonObject
                val kind = (reason?.get("kind") as? JsonPrimitive)?.contentOrNull
                val why = (reason?.get("message") as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }
                val list = when (kind) {
                    "error" -> t.entries + Entry.Failed(why)
                    "interrupted" -> t.entries + Entry.Stopped
                    else -> t.entries
                }
                t.copy(entries = list, running = false, streamed = false, approvals = emptyMap())
            }
            "error" -> t.copy(entries = t.entries + Entry.Problem(event.text("message")), running = false)
            else -> t
        }
    }
}

private fun List<Entry>.appendReply(text: String, separator: String = ""): List<Entry> {
    val last = lastOrNull()
    return if (last is Entry.Assistant) {
        dropLast(1) + Entry.Assistant(if (last.text.isEmpty()) text else last.text + separator + text)
    } else {
        this + Entry.Assistant(text)
    }
}
