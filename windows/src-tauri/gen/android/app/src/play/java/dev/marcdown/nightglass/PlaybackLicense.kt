package dev.marcdown.nightglass

import java.security.PublicKey
import java.security.Signature

internal const val UNLOCK = "nightglass_tv_unlock"
internal const val WEEK = 7L * 24 * 60 * 60 * 1000

internal data class PlaybackLicense(val started: Long = 0, val owned: Boolean = false) {
    fun start(now: Long) = if (started == 0L && !owned) copy(started = now) else this

    fun state(now: Long) = when {
        owned -> "owned"
        started == 0L -> "available"
        now < started || now - started >= WEEK -> "expired"
        else -> "trial"
    }

    fun allowed(now: Long) = owned || state(now) == "trial"
}

internal fun signedReceipt(key: PublicKey, json: String, signature: ByteArray): Boolean =
    Signature.getInstance("SHA1withRSA").run {
        initVerify(key)
        update(json.toByteArray())
        verify(signature)
    }
