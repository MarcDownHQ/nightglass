package dev.marcdown.nightglass

import java.security.KeyPairGenerator
import java.security.Signature
import org.junit.Assert.*
import org.junit.Test

class PlayReceiptTest {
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
