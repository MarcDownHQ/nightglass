package dev.marcdown.nightglass

import java.security.PublicKey
import java.security.Signature

internal const val UNLOCK = "nightglass_tv_unlock"

internal fun signedReceipt(key: PublicKey, json: String, signature: ByteArray): Boolean =
    Signature.getInstance("SHA1withRSA").run {
        initVerify(key)
        update(json.toByteArray())
        verify(signature)
    }
