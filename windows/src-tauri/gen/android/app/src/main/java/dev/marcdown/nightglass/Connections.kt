package dev.marcdown.nightglass

import androidx.media3.common.C
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy.LoadErrorInfo
import java.io.IOException
import java.io.InterruptedIOException
import java.net.SocketTimeoutException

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

    /** `accepted`: the server had answered, so it may count the connection a moment longer. */
    @Synchronized
    fun leave(accepted: Boolean) {
        open--
        if (accepted) closedAt = System.nanoTime()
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

    /**
     * `patient`: a refusal just after a connection closed is asked again once, after a moment. Any other one is final.
     * Those connections are also told when they are over, by address. Segments are not: there are too many of them.
     */
    fun over(upstream: DataSource.Factory, patient: Boolean, tell: (String, String, Long, Long) -> Unit) =
        DataSource.Factory { Held(upstream.createDataSource(), patient, tell) }

    private inner class Held(
        private val upstream: DataSource,
        private val patient: Boolean,
        private val tell: (String, String, Long, Long) -> Unit,
    ) : DataSource by upstream {
        private var held = false
        private var accepted = false
        private var course: Course? = null

        private fun connect(dataSpec: DataSpec): Long {
            val course = if (patient) Course { outcome, ms, bytes -> tell(dataSpec.uri.toString(), outcome, ms, bytes) } else null
            this.course = course
            try {
                return upstream.open(dataSpec).also { accepted = true }
            } catch (e: IOException) {
                course?.end((e as? HttpDataSource.InvalidResponseCodeException)?.responseCode?.toString() ?: ending(e, "failed"))
                throw e
            }
        }

        override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
            try {
                return upstream.read(buffer, offset, length).also { course?.read(it) }
            } catch (e: IOException) {
                course?.end(ending(e, "cut"))
                throw e
            }
        }

        override fun open(dataSpec: DataSpec): Long {
            if (!held) enter()
            held = true
            try {
                return connect(dataSpec)
            } catch (e: HttpDataSource.InvalidResponseCodeException) {
                if (!patient || e.responseCode !in REFUSED || !justClosed()) throw e
            }
            upstream.close()
            try {
                Thread.sleep(2_000)
            } catch (_: InterruptedException) {
                throw InterruptedIOException()
            }
            return connect(dataSpec)
        }

        // Kotlin does not delegate the default methods of a Java interface.
        override fun getResponseHeaders(): Map<String, List<String>> = upstream.responseHeaders

        override fun close() {
            try {
                upstream.close()
            } finally {
                course?.end("closed")
                course = null
                if (held) leave(accepted)
                held = false
                accepted = false
            }
        }
    }

    companion object {
        @Volatile private var closedAt: Long? = null

        fun justClosed(now: Long = System.nanoTime()) = closedAt?.let { now - it < 10_000_000_000 } ?: false
    }
}

/** One connection, from its request on, told once when it is over. */
internal class Course(private val tell: (String, Long, Long) -> Unit) {
    private val since = System.nanoTime()
    private var bytes = 0L
    private var over = false

    fun read(count: Int) {
        if (count == C.RESULT_END_OF_INPUT) end("complete") else bytes += count
    }

    fun end(outcome: String) {
        if (over) return
        over = true
        tell(outcome, (System.nanoTime() - since) / 1_000_000, bytes)
    }
}

/** Why a connection broke: the server went silent, the player interrupted it, or `otherwise`. */
internal fun ending(e: IOException, otherwise: String): String {
    val causes = generateSequence<Throwable>(e) { it.cause }
    return when {
        causes.any { it is SocketTimeoutException } -> "timed out"
        causes.any { it is InterruptedIOException } -> "closed"
        else -> otherwise
    }
}

private val REFUSED = setOf(401, 403, 429, 458, 509)

/**
 * Media3 asks again three times in three seconds. A refusal had its second chance above, if it deserved one. Panels also
 * answer a wrong account with a 404.
 */
internal class StopWhenRefused : DefaultLoadErrorHandlingPolicy() {
    override fun getRetryDelayMsFor(info: LoadErrorInfo): Long {
        val code = (info.exception as? HttpDataSource.InvalidResponseCodeException)?.responseCode
        return if (code in REFUSED || code == 404) C.TIME_UNSET else super.getRetryDelayMsFor(info)
    }
}
