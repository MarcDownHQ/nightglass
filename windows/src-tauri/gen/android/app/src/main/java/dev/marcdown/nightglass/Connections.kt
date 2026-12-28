package dev.marcdown.nightglass

import androidx.media3.common.C
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy.LoadErrorInfo
import java.io.InterruptedIOException

/**
 * The connections one playback holds. Media3 opens the next video before it lets go of the previous one, which an
 * account limited to one connection can be refused for: this one's wait until `previous` has closed its own.
 */
internal class Connections(private var previous: Connections?, private val patience: Long = 3_000) {
    private var open = 0

    fun enter() {
        synchronized(this) { previous }?.awaitClosed(patience)
        synchronized(this) {
            previous = null
            open++
        }
    }

    @Synchronized
    fun leave() {
        open--
        (this as Object).notifyAll()
    }

    @Synchronized
    private fun awaitClosed(patience: Long) {
        // Replaced before it opened anything: the one before it may still be closing.
        previous?.awaitClosed(patience)
        val end = System.nanoTime() + patience * 1_000_000
        try {
            while (open > 0) {
                val left = (end - System.nanoTime()) / 1_000_000
                if (left <= 0) return
                (this as Object).wait(left)
            }
        } catch (_: InterruptedException) {
            throw InterruptedIOException()
        }
    }

    /** `patient`: a refusal is asked again once, after a moment, as the server may still count the connection just closed. */
    fun over(upstream: DataSource.Factory, patient: Boolean) = DataSource.Factory { Held(upstream.createDataSource(), patient) }

    private inner class Held(private val upstream: DataSource, private val patient: Boolean) : DataSource by upstream {
        private var held = false

        override fun open(dataSpec: DataSpec): Long {
            if (!held) enter()
            held = true
            try {
                return upstream.open(dataSpec)
            } catch (e: HttpDataSource.InvalidResponseCodeException) {
                if (!patient || e.responseCode !in REFUSED) throw e
            }
            upstream.close()
            try {
                Thread.sleep(2_000)
            } catch (_: InterruptedException) {
                throw InterruptedIOException()
            }
            return upstream.open(dataSpec)
        }

        // Kotlin does not delegate the default methods of a Java interface.
        override fun getResponseHeaders(): Map<String, List<String>> = upstream.responseHeaders

        override fun close() {
            try {
                upstream.close()
            } finally {
                if (held) leave()
                held = false
            }
        }
    }
}

private val REFUSED = setOf(401, 403, 429, 458, 509)

/** Media3 asks again three times in three seconds. A refusal was already given its second chance above. */
internal class StopWhenRefused : DefaultLoadErrorHandlingPolicy() {
    override fun getRetryDelayMsFor(info: LoadErrorInfo): Long {
        val refused = (info.exception as? HttpDataSource.InvalidResponseCodeException)?.responseCode in REFUSED
        return if (refused) C.TIME_UNSET else super.getRetryDelayMsFor(info)
    }
}
