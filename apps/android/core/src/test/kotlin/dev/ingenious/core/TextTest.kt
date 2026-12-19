package dev.ingenious.core

import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class TextTest {
    @Test
    fun placeholders_are_filled_by_name() {
        assertEquals("Paired with 10.0.0.2", "Paired with {host}".fill("host" to "10.0.0.2"))
        assertEquals("3 of 5", "{done} of {total}".fill("total" to 5, "done" to 3))
        assertEquals("Hi {name}", "Hi {name}".fill("other" to 1))
        assertEquals("No marks", "No marks".fill())
    }

    @Test
    fun the_host_language_is_read_from_the_interface_preferences() {
        assertEquals("zh-Hans", hostLanguage(Json.parseToJsonElement("""{"language":"zh-Hans"}""")))
        assertEquals("ta", hostLanguage(Json.parseToJsonElement("""{"language":" ta "}""")))
        assertNull(hostLanguage(Json.parseToJsonElement("""{}""")))
        assertNull(hostLanguage(Json.parseToJsonElement("""{"language":"<script>"}""")))
        assertNull(hostLanguage(Json.parseToJsonElement("""{"language":3}""")))
        assertNull(hostLanguage(null))
    }
}
