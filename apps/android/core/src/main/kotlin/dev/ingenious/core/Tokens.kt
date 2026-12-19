package dev.ingenious.core

/**
 * The colours the app uses, copied from the shared design tokens in
 * docs/design/tokens.css so the phone looks like the desktop and the web.
 * A test compares every value with that file, so a token change fails the
 * build until it is copied here too.
 */
data class Palette(
    val ground: Long,
    val surface: Long,
    val surfaceRaised: Long,
    val surfaceSunken: Long,
    val line: Long,
    val lineStrong: Long,
    val ink: Long,
    val inkMuted: Long,
    val onInk: Long,
    val proof: Long,
    val onProof: Long,
    val proofWash: Long,
    val gate: Long,
    val onGate: Long,
    val gateInk: Long,
    val gateWash: Long,
    val halt: Long,
    val onHalt: Long,
    val haltWash: Long,
) {
    /** Each colour under its token name, such as `surface-raised`. */
    fun byToken(): Map<String, Long> = mapOf(
        "ground" to ground,
        "surface" to surface,
        "surface-raised" to surfaceRaised,
        "surface-sunken" to surfaceSunken,
        "line" to line,
        "line-strong" to lineStrong,
        "ink" to ink,
        "ink-muted" to inkMuted,
        "on-ink" to onInk,
        "proof" to proof,
        "on-proof" to onProof,
        "proof-wash" to proofWash,
        "gate" to gate,
        "on-gate" to onGate,
        "gate-ink" to gateInk,
        "gate-wash" to gateWash,
        "halt" to halt,
        "on-halt" to onHalt,
        "halt-wash" to haltWash,
    )
}

object Tokens {
    val light = Palette(
        ground = 0xFFECEEEA,
        surface = 0xFFF8F9F6,
        surfaceRaised = 0xFFFFFFFF,
        surfaceSunken = 0xFFE1E4DE,
        line = 0xFFCDD2CA,
        lineStrong = 0xFF78827A,
        ink = 0xFF141A17,
        inkMuted = 0xFF4B5550,
        onInk = 0xFFF8F9F6,
        proof = 0xFF0B6673,
        onProof = 0xFFFFFFFF,
        proofWash = 0xFFD6EBEE,
        gate = 0xFFE5AD1C,
        onGate = 0xFF241A00,
        gateInk = 0xFF755200,
        gateWash = 0xFFF8ECC9,
        halt = 0xFFB5360E,
        onHalt = 0xFFFFFFFF,
        haltWash = 0xFFF9E0D6,
    )

    val dark = Palette(
        ground = 0xFF0F1311,
        surface = 0xFF161B18,
        surfaceRaised = 0xFF1E2521,
        surfaceSunken = 0xFF0A0D0C,
        line = 0xFF2C3530,
        lineStrong = 0xFF6B7870,
        ink = 0xFFEAEEE9,
        inkMuted = 0xFFA6B0A9,
        onInk = 0xFF0F1311,
        proof = 0xFF56CFD6,
        onProof = 0xFF06262B,
        proofWash = 0xFF10323A,
        gate = 0xFFF0BF3F,
        onGate = 0xFF241A00,
        gateInk = 0xFFF0BF3F,
        gateWash = 0xFF33290F,
        halt = 0xFFFF8F5E,
        onHalt = 0xFF2B0E02,
        haltWash = 0xFF3A1C10,
    )
}
