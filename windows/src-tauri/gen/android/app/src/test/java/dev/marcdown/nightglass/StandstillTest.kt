package dev.marcdown.nightglass

import org.junit.Assert.*
import org.junit.Test

class StandstillTest {
    @Test
    fun aValueThatStandsStillWhilePlayingIsStuckUntilItMoves() {
        val clock = Standstill(3_000)
        assertFalse(clock.check(true, 1_000, 0))
        assertFalse(clock.check(true, 1_000, 2_999))
        assertTrue(clock.check(true, 1_000, 3_000))
        assertTrue(clock.stuck)
        assertFalse(clock.check(true, 1_000, 9_000))
        assertTrue(clock.check(true, 1_250, 9_250))
        assertFalse(clock.stuck)
    }

    @Test
    fun pausedOrBufferingTimeDoesNotCount() {
        val clock = Standstill(3_000)
        clock.check(true, 1_000, 0)
        assertFalse(clock.check(false, 1_000, 10_000))
        assertFalse(clock.check(true, 1_000, 60_000))
        assertFalse(clock.check(true, 1_000, 62_000))
        assertTrue(clock.check(true, 1_000, 63_000))
        assertTrue(clock.check(false, 1_000, 63_250))
        assertFalse(clock.stuck)
    }
}
