package dev.marcdown.nightglass

import java.io.IOException
import java.io.InterruptedIOException
import java.net.SocketTimeoutException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.junit.Assert.*
import org.junit.Test

class ConnectionsTest {
    @Test
    fun opensOnceThePreviousPlaybackHasLetGo() {
        val old = Connections(null).apply { enter(); enter() }
        val new = Connections(old, 10_000)
        val opened = CountDownLatch(1)
        thread { new.enter(); opened.countDown() }
        old.leave(true)
        assertFalse(opened.await(100, TimeUnit.MILLISECONDS))
        old.leave(true)
        assertTrue(opened.await(5, TimeUnit.SECONDS))
        new.enter()
    }

    @Test
    fun waitsForTheOneBeforeAPlaybackThatOpenedNothing() {
        val old = Connections(null).apply { enter() }
        val new = Connections(Connections(old), 10_000)
        val opened = CountDownLatch(1)
        thread { new.enter(); opened.countDown() }
        assertFalse(opened.await(100, TimeUnit.MILLISECONDS))
        old.leave(true)
        assertTrue(opened.await(5, TimeUnit.SECONDS))
    }

    @Test
    fun doesNotWaitForeverForAConnectionThatStays() {
        val old = Connections(null).apply { enter() }
        Connections(old, 50).enter()
    }

    @Test
    fun onlyAnAcceptedConnectionJustClosedExcusesARefusal() {
        val connections = Connections(null).apply { enter(); enter() }
        connections.leave(true)
        val closed = System.nanoTime()
        assertTrue(Connections.justClosed(closed))
        assertFalse(Connections.justClosed(closed + 11_000_000_000))
        val before = System.nanoTime() + 10_000_000_000
        Thread.sleep(5)
        connections.leave(false)
        assertFalse(Connections.justClosed(before))
    }

    @Test
    fun tellsOnceHowAConnectionEnded() {
        val told = mutableListOf<Pair<String, Long>>()
        fun course() = Course { outcome, _, bytes -> told += outcome to bytes }
        course().apply { read(100); read(50); read(-1); end("closed") }
        course().apply { read(10); end("cut"); end("closed") }
        course().end("458")
        assertEquals(listOf("complete" to 150L, "cut" to 10L, "458" to 0L), told)
    }

    @Test
    fun tellsAServerThatCutsFromASilentOneAndFromThePlayer() {
        assertEquals("cut", ending(IOException(IOException("unexpected end of stream")), "cut"))
        assertEquals("timed out", ending(IOException(SocketTimeoutException()), "cut"))
        assertEquals("closed", ending(InterruptedIOException(), "failed"))
    }
}
