package io.ciacco.app.core

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayInputStream

class YtmSidecarCredentialTest {
    private val fixtureToken = "a".repeat(64)

    private fun record(origin: String = "http://127.0.0.1:47910", token: String = fixtureToken, pluginId: String = "yt-music") =
        JSONObject().put("pluginId", pluginId).put("origin", origin).put("token", token).toString().toByteArray()

    @Test fun acceptsOnlyExactManagementCredentialAndRetainsOrigin() {
        val credential = YtmSidecarCredential.parse(record()) ?: error("fixture rejected")
        assertEquals("http://127.0.0.1:47910", credential.origin)
        val encoded = JSONObject(credential.encoded().toString(Charsets.UTF_8))
        assertEquals("yt-music", encoded.getString("pluginId"))
        assertEquals(credential.origin, encoded.getString("origin"))
        assertEquals(fixtureToken, encoded.getString("token"))
        assertFalse(credential.toString().contains(fixtureToken))
    }

    @Test fun rejectsOtherProvidersTokensAndUnsafeOrigins() {
        for (origin in listOf(
            "http://127.0.0.1:0", "http://127.0.0.1:65536", "http://127.0.0.1:047910",
            "http://localhost:47910", "http://192.168.0.1:47910", "http://[::1]:47910",
            "http://127.0.0.1:47910/path", "http://127.0.0.1:47910?query=x",
            "http://user@127.0.0.1:47910", "https://127.0.0.1:47910",
        )) assertNull("origin $origin", YtmSidecarCredential.parse(record(origin = origin)))
        assertNull(YtmSidecarCredential.parse(record(pluginId = "ytm-bridge")))
        assertNull(YtmSidecarCredential.parse(record(token = "ytm_$fixtureToken")))
        assertNull(YtmSidecarCredential.parse(record(token = "b".repeat(63))))
        assertNull(YtmSidecarCredential.parse(record(token = "B".repeat(64))))
        assertNull(YtmSidecarCredential.parse(record(token = "${fixtureToken}\n")))
        assertNull(YtmSidecarCredential.parse("{".toByteArray()))
        assertNull(YtmSidecarCredential.parse(ByteArray(16 * 1024 + 1)))
    }

    @Test fun boundedReadRejectsOversizedPublicationBeforeParsing() {
        assertArrayEquals(byteArrayOf(1, 2, 3), YtmSidecarManager.readBounded(ByteArrayInputStream(byteArrayOf(1, 2, 3)), 3))
        try {
            YtmSidecarManager.readBounded(ByteArrayInputStream(ByteArray(4097)), 4096)
            fail("oversized publication accepted")
        } catch (_: IllegalStateException) { }
    }

    @Test fun timingPipeForwardsOnlyAllowlistedNumericLines() {
        val accepted = listOf(
            "CIACCO_TIMING stage=visitor ms=815 outcome=ok",
            "CIACCO_TIMING stage=album_enrich ms=750 outcome=error",
            "CIACCO_TIMING stage=resolve ms=50 outcome=ok",
        )
        val input = listOf(
            "token=secret",
            accepted[0],
            "CIACCO_TIMING stage=resolve ms=123 outcome=ok token=secret",
            "CIACCO_TIMING stage=unknown ms=12 outcome=ok",
            "CIACCO_TIMING stage=first_chunk ms=-1 outcome=ok",
            "a".repeat(4000) + accepted[0],
            accepted[1],
            accepted[2],
        ).joinToString("\r\n", postfix = "\r\n")
        val forwarded = mutableListOf<String>()
        YtmSidecarManager.drainTimingLines(ByteArrayInputStream(input.toByteArray())) { forwarded.add(it) }
        assertEquals(accepted, forwarded)
    }
}
