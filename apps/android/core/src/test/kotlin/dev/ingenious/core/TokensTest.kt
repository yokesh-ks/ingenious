package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals

class TokensTest {
    /** The `--name: #rrggbb;` values in one theme block of tokens.css. */
    private fun theme(css: String, selector: String): Map<String, Long> {
        val start = css.indexOf(selector)
        val block = css.substring(css.indexOf('{', start) + 1, css.indexOf('}', start))
        return Regex("""--([a-z-]+):\s*#([0-9a-fA-F]{6})\s*;""").findAll(block)
            .associate { it.groupValues[1] to (0xFF000000 or it.groupValues[2].toLong(16)) }
    }

    @Test
    fun the_palettes_match_the_shared_tokens() {
        val css = repoRoot.resolve("docs/design/tokens.css").readText()
        val light = theme(css, ":root")
        val dark = theme(css, "[data-theme=\"dark\"]")
        for ((name, value) in Tokens.light.byToken()) {
            assertEquals(light[name], value, "light --$name")
        }
        for ((name, value) in Tokens.dark.byToken()) {
            assertEquals(dark[name], value, "dark --$name")
        }
    }
}
