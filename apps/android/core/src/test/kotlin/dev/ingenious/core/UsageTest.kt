package dev.ingenious.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class UsageTest {
    private val pairing = Pairing("http://10.0.0.2:3000", "d1", "t1", 0)

    private val usage = """[
        {"provider":"openrouter","provider_name":"OpenRouter","kind":"api_key","account":"default","configured":true,
         "report":{"provider":"openrouter","account":"default",
           "meters":[{"label":"key_limit","percent":72.5,"resets_at":1766000000}],
           "balances":[{"label":"remaining","amount":4.5,"currency":"USD"}],
           "requests":null,"tokens":null,"models":[],"fetched_at":1765990000},
         "last_error":null,"next_poll_at":null},
        {"provider":"zai","provider_name":"Z.ai","kind":"subscription","account":"work","configured":true,
         "report":{"provider":"zai","account":"work","meters":[{"label":"5h","percent":93,"resets_at":null}],
           "balances":[],"fetched_at":1765990001},
         "last_error":"rate limited","next_poll_at":null},
        {"provider":"anthropic","provider_name":"Anthropic","kind":"api_key","account":"default","configured":false,
         "report":{"meters":[{"label":"x","percent":99}],"balances":[]},"last_error":null,"next_poll_at":null},
        {"provider_name":"Broken"}
    ]"""

    @Test
    fun accounts_read_meters_balances_and_errors() = runTestBlocking {
        val result = listUsage(FakeHttp { json(200, usage) }, pairing) as Outcome.Ok
        assertEquals(listOf("openrouter", "zai", "anthropic"), result.value.map { it.provider })
        val first = result.value[0]
        assertEquals(listOf(UsageMeter("key_limit", 72.5, 1766000000)), first.meters)
        assertEquals(listOf(UsageBalance("remaining", 4.5, "USD")), first.balances)
        assertEquals(true, first.isDefaultAccount)
        assertEquals(1765990000L, first.fetchedAt)
        assertNull(result.value[1].meters.single().resetsAt)
        assertEquals("rate limited", result.value[1].lastError)
        assertEquals(false, result.value[1].isDefaultAccount)
    }

    @Test
    fun the_worst_meter_ignores_accounts_that_arent_set_up() = runTestBlocking {
        val accounts = (listUsage(FakeHttp { json(200, usage) }, pairing) as Outcome.Ok).value
        val worst = worstMeter(accounts)!!
        assertEquals("zai", worst.provider)
        assertEquals(Tone.Near, worst.tone)
        assertNull(worstMeter(emptyList()))
    }

    @Test
    fun tones_step_at_seventy_and_ninety() {
        assertEquals(Tone.Fine, tone(69.9))
        assertEquals(Tone.Watch, tone(70.0))
        assertEquals(Tone.Near, tone(90.0))
    }

    @Test
    fun refresh_posts_and_reads_the_same_shape() = runTestBlocking {
        val http = FakeHttp { json(200, "[]") }
        assertEquals(Outcome.Ok(emptyList()), refreshUsage(http, pairing))
        val request = http.requests.single()
        assertEquals("POST", request.method)
        assertEquals("http://10.0.0.2:3000/api/usage/refresh", request.url)
        assertEquals("Bearer t1", request.headers["Authorization"])
    }
}

private fun runTestBlocking(block: suspend () -> Unit) = kotlinx.coroutines.test.runTest { block() }
