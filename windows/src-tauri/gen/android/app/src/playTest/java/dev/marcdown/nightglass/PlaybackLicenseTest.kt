package dev.marcdown.nightglass

import java.security.KeyPairGenerator
import java.security.Signature
import org.junit.Assert.*
import org.junit.Test

class PlaybackLicenseTest {
    private val now = 1_800_000_000_000L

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
    fun aLockedSwitchClearsSampleAccessWithoutStartingTheTrial() {
        val fresh = PlaybackLicense()
        val expired = fresh.start(now)
        val sample = PlayArgs().apply { url = "https://nightglass.marcdown.dev/sea.mp4" }
        val channel = PlayArgs().apply { url = "https://example.org/live" }
        for (license in listOf(fresh, expired)) {
            val licensed = license.allowed(now + WEEK)
            var current: String? = sample.playbackId(licensed) { fail("Sample denied") }
            assertTrue(playbackAllowed(licensed, current))
            assertThrows(IllegalStateException::class.java) {
                current = channel.playbackId(licensed) { current = null }
            }
            assertNull(current)
            assertFalse(playbackAllowed(licensed, current))
            val paidItem = channel.playbackId(true) { fail("Paid channel denied") }
            assertFalse(playbackAllowed(false, paidItem))
        }
        assertEquals(0L, fresh.started)
    }

    @Test
    fun trialRequiresConsentAndEndsExactlySevenDaysLater() {
        val fresh = PlaybackLicense()
        assertEquals("available", fresh.state(now))
        assertFalse(fresh.allowed(now))
        val trial = fresh.start(now)
        assertTrue(trial.allowed(now))
        assertTrue(trial.allowed(now + WEEK - 1))
        assertFalse(trial.allowed(now - 1))
        assertEquals("expired", trial.state(now + WEEK))
        assertFalse(trial.allowed(now + WEEK))
        assertEquals(trial, trial.start(now + WEEK))
    }

    @Test
    fun refundRestoresOnlyRemainingTrialTime() {
        val paid = PlaybackLicense(now, true)
        assertTrue(paid.allowed(now + 4 * WEEK))
        assertEquals("owned", paid.state(now))
        assertEquals(paid, paid.start(now + WEEK))
        val refunded = paid.copy(owned = false)
        assertTrue(refunded.allowed(now + 1))
        assertFalse(refunded.allowed(now + WEEK))
        assertEquals(0L, PlaybackLicense(owned = true).start(now).started)
    }

    @Test
    fun staleOwnershipRequiresAConfirmedQueryBeforeStoppingRetries() {
        assertFalse(acknowledgementSettled(querySucceeded = false, stillUnacknowledged = false))
        assertFalse(acknowledgementSettled(querySucceeded = true, stillUnacknowledged = true))
        assertTrue(acknowledgementSettled(querySucceeded = true, stillUnacknowledged = false))
    }

    @Test
    fun receiptsMustMatchTheSignedData() {
        val key = KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()
        val data = """{"productId":"$UNLOCK"}"""
        val signature = Signature.getInstance("SHA1withRSA").run {
            initSign(key.private)
            update(data.toByteArray())
            sign()
        }
        assertTrue(signedReceipt(key.public, data, signature))
        assertFalse(signedReceipt(key.public, "{}", signature))
    }
}
