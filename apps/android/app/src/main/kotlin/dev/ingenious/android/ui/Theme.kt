package dev.ingenious.android.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import dev.ingenious.core.Palette
import dev.ingenious.core.Tokens

private fun Palette.scheme(dark: Boolean): ColorScheme {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = Color(proof),
        onPrimary = Color(onProof),
        primaryContainer = Color(proofWash),
        onPrimaryContainer = Color(ink),
        secondary = Color(gateInk),
        onSecondary = Color(onGate),
        secondaryContainer = Color(gateWash),
        onSecondaryContainer = Color(ink),
        error = Color(halt),
        onError = Color(onHalt),
        errorContainer = Color(haltWash),
        onErrorContainer = Color(ink),
        background = Color(ground),
        onBackground = Color(ink),
        surface = Color(surface),
        onSurface = Color(ink),
        surfaceVariant = Color(surfaceSunken),
        onSurfaceVariant = Color(inkMuted),
        surfaceContainer = Color(surfaceRaised),
        outline = Color(lineStrong),
        outlineVariant = Color(line),
    )
}

/** The Material theme in the shared design tokens' colours. */
@Composable
fun IngeniousTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val palette = if (dark) Tokens.dark else Tokens.light
    MaterialTheme(colorScheme = palette.scheme(dark), content = content)
}
