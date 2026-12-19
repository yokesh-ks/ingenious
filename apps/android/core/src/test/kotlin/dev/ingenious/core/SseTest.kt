package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals

class SseTest {
    @Test
    fun events_split_across_chunks_come_out_whole() {
        val parser = SseParser()
        assertEquals(emptyList(), parser.push("id: 4\nevent: text_delta\nda"))
        val events = parser.push("ta: {\"a\":1}\n\n: keep-alive\n\nid: 5\r\ndata: x\r\ndata: y\r\n\r\n")
        assertEquals(listOf(SseEvent("4", "text_delta", "{\"a\":1}"), SseEvent("5", null, "x\ny")), events)
    }

    @Test
    fun a_crlf_split_between_chunks_is_one_line_end() {
        val parser = SseParser()
        parser.push("data: a\r")
        assertEquals(listOf(SseEvent(null, null, "a")), parser.push("\n\r\n"))
    }
}
