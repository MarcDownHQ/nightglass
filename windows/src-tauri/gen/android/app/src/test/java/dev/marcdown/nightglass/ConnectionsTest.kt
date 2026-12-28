package dev.marcdown.nightglass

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
        old.leave()
        assertFalse(opened.await(100, TimeUnit.MILLISECONDS))
        old.leave()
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
        old.leave()
        assertTrue(opened.await(5, TimeUnit.SECONDS))
    }

    @Test
    fun doesNotWaitForeverForAConnectionThatStays() {
        val old = Connections(null).apply { enter() }
        Connections(old, 50).enter()
    }
}
