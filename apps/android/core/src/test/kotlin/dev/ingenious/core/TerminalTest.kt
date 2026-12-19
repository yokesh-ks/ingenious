package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class TerminalTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    private fun TerminalBuffer.feed(text: String) = feed(text.toByteArray())

    @Test
    fun colours_are_dropped_and_lines_split() {
        val buffer = TerminalBuffer()
        buffer.feed("\u001b[1;32mok\u001b[0m done\r\nnext")
        assertEquals(listOf("ok done", "next"), buffer.text)
    }

    @Test
    fun a_carriage_return_overwrites_and_an_erase_clears_the_rest() {
        val buffer = TerminalBuffer()
        buffer.feed("progress 10%\rprogress 100%\r\n")
        buffer.feed("abcdef\r\u001b[Kxy\u001b]0;title\u0007z")
        assertEquals(listOf("progress 100%", "xyz"), buffer.text)
    }

    @Test
    fun backspace_moves_back_and_a_clear_screen_empties_it() {
        val buffer = TerminalBuffer()
        buffer.feed("cat\b\bow\r\n")
        assertEquals(listOf("cow", ""), buffer.text)
        buffer.feed("\u001b[H\u001b[2Jfresh")
        assertEquals(listOf("fresh"), buffer.text)
    }

    @Test
    fun a_character_split_across_frames_is_joined() {
        val buffer = TerminalBuffer()
        val bytes = "café ✓".toByteArray()
        buffer.feed(bytes.copyOfRange(0, 4))
        buffer.feed(bytes.copyOfRange(4, 6))
        buffer.feed(bytes.copyOfRange(6, bytes.size))
        assertEquals(listOf("café ✓"), buffer.text)
    }

    @Test
    fun only_the_last_lines_are_kept() {
        val buffer = TerminalBuffer(maxLines = 3)
        buffer.feed((1..10).joinToString("\n"))
        assertEquals(listOf("8", "9", "10"), buffer.text)
    }

    @Test
    fun the_socket_streams_output_and_reports_an_exit() = runTestBlocking {
        val http = FakeHttp { null }
        val connection = TerminalConnection(http, pairing, "s 1")
        val socket = http.sockets.single()
        assertEquals("http://10.0.0.2:3000/api/sessions/s%201/terminal", http.requests.single().url)
        assertEquals("Bearer t1", http.requests.single().headers["Authorization"])
        socket.incoming.trySend(Frame.Bytes("$ ls\r\n".toByteArray()))
        socket.incoming.trySend(Frame.Text("""{"type":"exit"}"""))
        socket.incoming.close()
        var updates = 0
        assertEquals(TerminalEnd.Exited, connection.run { updates += 1 })
        assertEquals(1, updates)
        assertEquals(listOf("$ ls", ""), connection.buffer.text)
    }

    @Test
    fun input_is_sent_as_an_input_message() {
        val http = FakeHttp { null }
        val connection = TerminalConnection(http, pairing, "s1")
        assertTrue(connection.send("echo \"hi\"\r"))
        assertEquals("""{"type":"input","data":"echo \"hi\"\r"}""", http.sockets.single().sent.single())
        connection.close()
        assertFalse(connection.send("x"))
        assertFalse(isTerminalExit("not json"))
    }
}

private fun runTestBlocking(block: suspend () -> Unit) = kotlinx.coroutines.test.runTest { block() }
