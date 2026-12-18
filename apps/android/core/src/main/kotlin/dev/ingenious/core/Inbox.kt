package dev.ingenious.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/** What an inbox event is about (the host's `InboxKind`). */
enum class InboxKind(val wire: String) {
    ApprovalRequested("approval_requested"),
    AgentQuestion("agent_question"),
    RunFinished("run_finished"),
    RunFailed("run_failed"),
    ReviewCompleted("review_completed"),
    ScanCompleted("scan_completed"),
    RoutineDelivered("routine_delivered"),
    UsageAlert("usage_alert"),
    Capture("capture"),
    ;

    companion object {
        fun of(wire: String): InboxKind? = entries.firstOrNull { it.wire == wire }
    }
}

/** One event in the host's Activity Inbox (`GET /api/inbox`). */
data class InboxItem(
    val id: String,
    val kind: InboxKind,
    /** The session's title, or what the event is about. */
    val title: String,
    val sessionId: String?,
    val callId: String?,
    val read: Boolean,
    val createdAt: Long,
)

internal fun readInboxItem(obj: JsonObject): InboxItem? {
    fun text(name: String) = (obj[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull
    val id = text("id") ?: return null
    // A kind newer than this app is left out rather than shown wrongly.
    val kind = text("kind")?.let(InboxKind::of) ?: return null
    return InboxItem(
        id = id,
        kind = kind,
        title = text("title").orEmpty(),
        sessionId = text("session_id"),
        callId = text("call_id"),
        read = (obj["read"] as? JsonPrimitive)?.booleanOrNull ?: false,
        createdAt = (obj["created_at"] as? JsonPrimitive)?.longOrNull ?: 0,
    )
}

/** The inbox, newest first. */
suspend fun listInbox(http: Http, pairing: Pairing): Outcome<List<InboxItem>> =
    ask(http, HttpRequest("GET", "${pairing.host}/api/inbox", pairing.auth())) { body ->
        (runCatching { Json.parseToJsonElement(body) }.getOrNull() as? JsonArray)
            ?.mapNotNull { (it as? JsonObject)?.let(::readInboxItem) }
            ?.sortedByDescending { it.createdAt }
    }

/** Marks one inbox event read. */
suspend fun markInboxRead(http: Http, pairing: Pairing, id: String): Outcome<Unit> =
    ask(http, HttpRequest("POST", "${pairing.host}/api/inbox/${pathPart(id)}/read", pairing.auth())) { }

/** Marks every inbox event read. */
suspend fun markInboxAllRead(http: Http, pairing: Pairing): Outcome<Unit> =
    ask(http, HttpRequest("POST", "${pairing.host}/api/inbox/read-all", pairing.auth())) { }

/** An answer to an approval. The phone offers approve and deny (#589). */
enum class Decision(val wire: String) { Approve("approve"), Deny("deny") }

/**
 * The approvals still waiting: unread `approval_requested` events, since
 * the host marks one read once anyone answers its card.
 */
suspend fun listPendingApprovals(http: Http, pairing: Pairing): Outcome<List<InboxItem>> =
    when (val inbox = listInbox(http, pairing)) {
        is Outcome.Ok -> Outcome.Ok(
            inbox.value.filter {
                it.kind == InboxKind.ApprovalRequested && !it.read && it.sessionId != null && it.callId != null
            },
        )
        is Outcome.Failed -> inbox
    }

/**
 * Answers the approval a session waits on. [ChatFailure.Gone] means
 * nothing waits on it any more: someone answered it already, or the run
 * ended. The host's audit records the answer as this phone's.
 */
suspend fun answerApproval(
    http: Http,
    pairing: Pairing,
    session: String,
    callId: String,
    decision: Decision,
): Outcome<Unit> = ask(
    http,
    HttpRequest(
        "POST",
        "${pairing.host}/api/sessions/${pathPart(session)}/agent-events/approvals/${pathPart(callId)}",
        pairing.auth() + ("Content-Type" to "application/json"),
        buildJsonObject { put("decision", decision.wire) }.toString(),
    ),
) { }
