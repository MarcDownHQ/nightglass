package dev.marcdown.nightglass

import org.junit.Assert.*
import org.junit.Test

class PlaybackGateTest {
    @Test
    fun onlyTheStandaloneNightglassClipIsASample() {
        val clip = "https://nightglass.marcdown.dev/sea.mp4"
        fun sample(change: PlayArgs.() -> Unit = {}) = PlayArgs().apply { url = clip }.apply(change).isSample()

        assertTrue(sample())
        assertTrue(sample { headers = emptyMap() })
        assertFalse(sample { url = "https://example.org/sea.mp4" })
        assertFalse(sample { url = "https://nightglass.marcdown.dev/other.mp4" })
        assertFalse(sample { url = "$clip?extra=1" })
        assertFalse(sample { headers = mapOf("Referer" to "https://example.org") })
        assertFalse(sample { licenseUrl = "https://example.org/license" })
        assertFalse(sample { manifest = "dash" })
        assertFalse(sample { tracks = arrayOf(ProviderTrack().apply { url = "https://example.org/audio" }) })
    }

    @Test
    fun aLockedSwitchClearsSampleAccess() {
        val sample = PlayArgs().apply { url = "https://nightglass.marcdown.dev/sea.mp4" }
        val channel = PlayArgs().apply { url = "https://example.org/live" }
        var current: String? = sample.playbackId(false) { fail("Sample denied") }
        assertTrue(playbackAllowed(false, current))
        assertThrows(IllegalStateException::class.java) {
            current = channel.playbackId(false) { current = null }
        }
        assertNull(current)
        assertFalse(playbackAllowed(false, current))
        val paidItem = channel.playbackId(true) { fail("Paid channel denied") }
        assertTrue(playbackAllowed(true, paidItem))
        assertFalse(playbackAllowed(false, paidItem))
    }
}
