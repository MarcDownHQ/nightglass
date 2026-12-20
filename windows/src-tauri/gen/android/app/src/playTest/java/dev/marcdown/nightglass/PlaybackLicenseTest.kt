package dev.marcdown.nightglass

import java.security.KeyPairGenerator
import java.security.Signature
import org.junit.Assert.*
import org.junit.Test

class PlaybackLicenseTest {
    private val now = 1_800_000_000_000L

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
