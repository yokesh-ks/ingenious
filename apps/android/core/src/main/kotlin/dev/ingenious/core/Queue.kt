package dev.ingenious.core

import java.util.UUID
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Something the phone did while the host was out of reach (#595). */
@Serializable
sealed interface Queued {
    val id: String
    val session: String
    val queuedAt: Long
}

/** A chat message waiting to be sent. */
@Serializable
@SerialName("message")
data class QueuedMessage(
    override val id: String,
    override val session: String,
    val text: String,
    override val queuedAt: Long,
) : Queued

/** An answer to an approval waiting to be sent. [decision] is a [Decision]'s wire name. */
@Serializable
@SerialName("answer")
data class QueuedAnswer(
    override val id: String,
    override val session: String,
    val callId: String,
    val decision: String,
    override val queuedAt: Long,
) : Queued

/**
 * Something the host turned down when the queue was sent. [stale] means an
 * approval answer arrived after someone else answered it or it ended.
 */
@Serializable
data class QueueNotice(
    val item: Queued,
    val reason: String,
) {
    val stale: Boolean get() = item is QueuedAnswer && reason == REASON_GONE

    companion object {
        const val REASON_GONE = "gone"
        const val REASON_NOT_ALLOWED = "not_allowed"
        const val REASON_REFUSED = "refused"
    }
}

/** What [OfflineQueue.flush] did. [waiting] is what is still queued. */
data class FlushReport(val sent: List<Queued>, val notices: List<QueueNotice>, val waiting: Int)

@Serializable
private data class QueueState(
    val items: List<Queued> = emptyList(),
    val notices: List<QueueNotice> = emptyList(),
)

/** Where the queue is kept between runs of the app. */
interface QueueStore {
    fun load(): String?
    fun save(text: String)
}

/**
 * Messages and approval answers made while the host can't be reached,
 * kept on the phone and sent in order once it can. An answer the host
 * says is stale is not retried: it becomes a notice to show the user.
 */
class OfflineQueue(
    private val store: QueueStore,
    private val clock: () -> Long = System::currentTimeMillis,
    private val newId: () -> String = { UUID.randomUUID().toString() },
) {
    private val format = Json { ignoreUnknownKeys = true }
    private val state = MutableStateFlow(read())
    private val sending = Mutex()

    private val itemsFlow = MutableStateFlow(state.value.items)
    private val noticesFlow = MutableStateFlow(state.value.notices)

    /** What waits to be sent, oldest first. */
    val items: StateFlow<List<Queued>> = itemsFlow

    /** What the host turned down, until the user dismisses it. */
    val notices: StateFlow<List<QueueNotice>> = noticesFlow

    private fun read(): QueueState =
        store.load()?.let { runCatching { format.decodeFromString<QueueState>(it) }.getOrNull() } ?: QueueState()

    private fun change(block: (QueueState) -> QueueState) {
        state.update(block)
        val now = state.value
        store.save(format.encodeToString(QueueState.serializer(), now))
        itemsFlow.value = now.items
        noticesFlow.value = now.notices
    }

    fun addMessage(session: String, text: String): QueuedMessage =
        QueuedMessage(newId(), session, text, clock()).also { item -> change { it.copy(items = it.items + item) } }

    /** Queues an answer; a newer answer to the same approval replaces the older one. */
    fun addAnswer(session: String, callId: String, decision: Decision): QueuedAnswer =
        QueuedAnswer(newId(), session, callId, decision.wire, clock()).also { item ->
            change { s ->
                val others = s.items.filterNot { it is QueuedAnswer && it.session == session && it.callId == callId }
                s.copy(items = others + item)
            }
        }

    fun remove(id: String) = change { s -> s.copy(items = s.items.filterNot { it.id == id }) }

    fun dismiss(notice: QueueNotice) = change { s -> s.copy(notices = s.notices - notice) }

    /** Forgets everything, as when the phone is unpaired. */
    fun clear() = change { QueueState() }

    /**
     * Sends what is queued, oldest first. It stops at the first item the
     * host can't be reached for, keeping that one and the rest for later.
     */
    suspend fun flush(http: Http, pairing: Pairing): FlushReport = sending.withLock {
        val sent = mutableListOf<Queued>()
        val notices = mutableListOf<QueueNotice>()
        for (item in items.value) {
            val result = when (item) {
                is QueuedMessage -> sendMessage(http, pairing, item.session, item.text)
                is QueuedAnswer -> {
                    val decision = Decision.entries.firstOrNull { it.wire == item.decision } ?: Decision.Deny
                    answerApproval(http, pairing, item.session, item.callId, decision)
                }
            }
            when (result) {
                is Outcome.Ok -> {
                    sent += item
                    remove(item.id)
                }
                is Outcome.Failed -> {
                    val reason = when (result.failure) {
                        ChatFailure.Unreachable -> break
                        ChatFailure.Gone -> QueueNotice.REASON_GONE
                        ChatFailure.NotAllowed -> QueueNotice.REASON_NOT_ALLOWED
                        is ChatFailure.Refused -> QueueNotice.REASON_REFUSED
                    }
                    val notice = QueueNotice(item, reason)
                    notices += notice
                    change { s -> s.copy(items = s.items.filterNot { it.id == item.id }, notices = s.notices + notice) }
                }
            }
        }
        FlushReport(sent, notices, items.value.size)
    }
}

/** What became of an action the phone tried to send. */
sealed interface Delivery {
    data object Sent : Delivery

    /** The host was out of reach; the action waits in the queue. */
    data object Queued : Delivery

    data class Failed(val failure: ChatFailure) : Delivery
}

/** Answers an approval, queueing the answer when the host can't be reached. */
suspend fun OfflineQueue.answer(
    http: Http,
    pairing: Pairing,
    session: String,
    callId: String,
    decision: Decision,
): Delivery = when (val result = answerApproval(http, pairing, session, callId, decision)) {
    is Outcome.Ok -> Delivery.Sent
    is Outcome.Failed -> if (result.failure == ChatFailure.Unreachable) {
        addAnswer(session, callId, decision)
        Delivery.Queued
    } else {
        Delivery.Failed(result.failure)
    }
}
