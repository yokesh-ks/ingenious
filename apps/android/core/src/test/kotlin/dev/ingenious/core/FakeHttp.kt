package dev.ingenious.core

import java.io.IOException
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow

/** Answers requests from a script and records them. */
class FakeHttp(private val answer: (HttpRequest) -> HttpResponse?) : Http {
    val requests = mutableListOf<HttpRequest>()
    var streams: (HttpRequest) -> Pair<List<String>, StreamEnd> = { listOf<String>() to StreamEnd.Dropped }
    val sockets = mutableListOf<FakeSocket>()

    override suspend fun send(request: HttpRequest): HttpResponse {
        requests += request
        return answer(request) ?: throw IOException("unreachable")
    }

    override suspend fun stream(request: HttpRequest, onText: suspend (String) -> Unit): StreamEnd {
        requests += request
        val (chunks, end) = streams(request)
        for (chunk in chunks) onText(chunk)
        return end
    }

    override fun socket(request: HttpRequest): Socket {
        requests += request
        return FakeSocket().also { sockets += it }
    }
}

class FakeSocket : Socket {
    val incoming = Channel<Frame>(Channel.UNLIMITED)
    val sent = mutableListOf<String>()
    var closed = false

    override val frames: Flow<Frame> = incoming.receiveAsFlow()

    override fun send(text: String): Boolean {
        if (closed) return false
        sent += text
        return true
    }

    override fun close() {
        closed = true
        incoming.close()
    }
}

fun json(status: Int, body: String) = HttpResponse(status, body)
