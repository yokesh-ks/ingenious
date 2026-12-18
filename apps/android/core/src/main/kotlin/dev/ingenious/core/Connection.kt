package dev.ingenious.core

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withTimeoutOrNull

/** Where the phone's link to the host stands (#587). */
sealed interface Link {
    data object Connecting : Link

    data class Connected(val granted: Set<Capability>, val version: Int) : Link {
        val screens: List<Screen> get() = granted.screens()
    }

    /** The last try failed; the next one is in [retryInMs]. */
    data class Waiting(val attempt: Int, val retryInMs: Long, val status: Int? = null) : Link

    /** The host no longer knows this phone. */
    data object Revoked : Link

    data class Incompatible(val hostVersion: Int, val hostMinimum: Int) : Link
}

/**
 * Keeps the phone connected: shakes hands, checks again every
 * [heartbeatMs] so a revoke or a grant change shows, and after a failure
 * retries with [backoff]. Each successful handshake also reads the host's
 * language and hands it to [onLanguage] (#653).
 */
class Connection(
    private val http: Http,
    val pairing: Pairing,
    private val backoff: Backoff = Backoff(),
    private val heartbeatMs: Long = 30_000,
    private val onLanguage: suspend (String?) -> Unit = {},
) {
    private val current = MutableStateFlow<Link>(Link.Connecting)
    val state: StateFlow<Link> = current
    private val wake = Channel<Unit>(Channel.CONFLATED)

    /** The capabilities granted now; empty while not connected. */
    val granted: Set<Capability> get() = (current.value as? Link.Connected)?.granted.orEmpty()

    /**
     * Checks at once instead of waiting: the user tapped Try now, or a
     * request failed and the link may be down.
     */
    fun retryNow() {
        wake.trySend(Unit)
    }

    /** Runs until the caller is cancelled or the host revokes the phone. */
    suspend fun run() {
        var attempt = 0
        while (true) {
            if (current.value !is Link.Connected) current.value = Link.Connecting
            when (val result = handshake(http, pairing)) {
                is Handshake.Connected -> {
                    attempt = 0
                    current.value = Link.Connected(result.granted, result.version)
                    fetchHostLanguage(http, pairing).onSuccess { onLanguage(it) }
                    pause(heartbeatMs)
                }
                Handshake.Revoked -> {
                    current.value = Link.Revoked
                    return
                }
                is Handshake.Incompatible -> {
                    current.value = Link.Incompatible(result.hostVersion, result.hostMinimum)
                    pause(heartbeatMs)
                }
                Handshake.Unreachable, is Handshake.Refused -> {
                    attempt += 1
                    val wait = backoff.delayFor(attempt)
                    current.value = Link.Waiting(attempt, wait, (result as? Handshake.Refused)?.status)
                    pause(wait)
                }
            }
        }
    }

    private suspend fun pause(ms: Long) {
        withTimeoutOrNull(ms) { wake.receive() }
    }
}
