package dev.ingenious.core

import kotlin.random.Random

/**
 * How long to wait before reconnecting: doubling from [base] up to
 * [max], with up to a fifth added at random so phones don't retry in step.
 */
class Backoff(
    private val base: Long = 1_000,
    private val max: Long = 30_000,
    private val random: Random = Random.Default,
) {
    /** The wait before attempt [attempt], counted from 1 for the first retry. */
    fun delayFor(attempt: Int): Long {
        val exponent = (attempt - 1).coerceIn(0, 30)
        val plain = (base shl exponent).coerceAtMost(max).coerceAtLeast(base)
        val jitter = if (plain >= 5) random.nextLong(plain / 5 + 1) else 0
        return (plain + jitter).coerceAtMost(max)
    }
}
