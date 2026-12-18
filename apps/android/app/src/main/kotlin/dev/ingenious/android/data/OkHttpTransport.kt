package dev.ingenious.android.data

import dev.ingenious.core.Frame
import dev.ingenious.core.Http
import dev.ingenious.core.HttpRequest
import dev.ingenious.core.HttpResponse
import dev.ingenious.core.Socket
import dev.ingenious.core.StreamEnd
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.Callback
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString

/** The core's transport over OkHttp. */
class OkHttpTransport(
    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build(),
) : Http {
    /** Streams and sockets stay open; the host sends keep-alives. */
    private val longLived = client.newBuilder()
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .pingInterval(20, TimeUnit.SECONDS)
        .build()

    private fun HttpRequest.toOk(): Request {
        val builder = Request.Builder().url(url)
        headers.forEach { (name, value) -> builder.header(name, value) }
        val payload = body?.toRequestBody() ?: if (method == "GET" || method == "HEAD") null else "".toRequestBody()
        return builder.method(method, payload).build()
    }

    override suspend fun send(request: HttpRequest): HttpResponse {
        val call = client.newCall(request.toOk())
        return suspendCancellableCoroutine { continuation ->
            continuation.invokeOnCancellation { call.cancel() }
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    continuation.resumeWithException(e)
                }

                override fun onResponse(call: Call, response: Response) {
                    val answer = try {
                        response.use { HttpResponse(it.code, it.body?.string().orEmpty()) }
                    } catch (e: IOException) {
                        continuation.resumeWithException(e)
                        return
                    }
                    continuation.resume(answer)
                }
            })
        }
    }

    override suspend fun stream(request: HttpRequest, onText: suspend (String) -> Unit): StreamEnd =
        withContext(Dispatchers.IO) {
            val call = longLived.newCall(request.toOk())
            coroutineScope {
                // Cancelling the caller cancels the call, which ends the read.
                val watcher = launch {
                    try {
                        awaitCancellation()
                    } finally {
                        call.cancel()
                    }
                }
                try {
                    val response = call.execute()
                    response.use {
                        if (!it.isSuccessful) return@coroutineScope StreamEnd.Refused(it.code)
                        val reader = it.body?.charStream() ?: return@coroutineScope StreamEnd.Dropped
                        val chars = CharArray(4096)
                        while (true) {
                            val count = reader.read(chars)
                            if (count < 0) break
                            onText(String(chars, 0, count))
                        }
                    }
                    StreamEnd.Closed
                } catch (_: IOException) {
                    if (call.isCanceled()) StreamEnd.Closed else StreamEnd.Dropped
                } finally {
                    watcher.cancel()
                }
            }
        }

    override fun socket(request: HttpRequest): Socket {
        val incoming = Channel<Frame>(Channel.UNLIMITED)
        val socket = longLived.newWebSocket(
            request.toOk(),
            object : WebSocketListener() {
                override fun onMessage(webSocket: WebSocket, text: String) {
                    incoming.trySend(Frame.Text(text))
                }

                override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                    incoming.trySend(Frame.Bytes(bytes.toByteArray()))
                }

                override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                    incoming.close()
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    incoming.close()
                }
            },
        )
        return object : Socket {
            override val frames: Flow<Frame> = incoming.receiveAsFlow()
            override fun send(text: String): Boolean = socket.send(text)
            override fun close() {
                socket.close(1000, null)
                incoming.close()
            }
        }
    }
}
