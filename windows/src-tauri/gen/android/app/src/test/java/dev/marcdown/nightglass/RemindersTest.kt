package dev.marcdown.nightglass

import org.junit.Assert.*
import org.junit.Test

class RemindersTest {
    private val start = 1_800_000_000_000
    private fun reminder(id: Int, at: Long = start, told: Boolean = false) = Upcoming(id, "Quiz Night starts", "13:30", at, at + 3_600_000, told)

    @Test
    fun anExactAlarmComesOnTime() {
        assertFalse(reminder(1).isDue(start - 1, true))
        assertTrue(reminder(1).isDue(start, true))
    }

    @Test
    fun anInexactOneComesEarlyRatherThanLate() {
        assertEquals(start, reminder(1).opens(false) + REMINDER_WINDOW)
        assertFalse(reminder(1).isDue(start - REMINDER_WINDOW - 1, false))
        assertTrue(reminder(1).isDue(start - REMINDER_WINDOW, false))
    }

    @Test
    fun nothingIsToldTwiceNorAfterTheProgramme() {
        assertFalse(reminder(1, told = true).isDue(start, true))
        assertTrue(reminder(1).isDue(start + 3_599_999, true))
        assertFalse(reminder(1).isDue(start + 3_600_000, true))
    }

    @Test
    fun aNewListTakesThePlaceOfTheOldOneAndRemembersWhatWasTold() {
        val held = listOf(reminder(1, told = true), reminder(2), reminder(3, told = true))
        val next = replaced(held, listOf(reminder(4, start + 9), reminder(2, start + 5), reminder(1)))
        assertEquals(listOf(1, 2, 4), next.map { it.id })
        assertEquals(listOf(true, false, false), next.map { it.told })
    }

    @Test
    fun theSoonestAreHeldWhenThereAreTooMany() {
        val next = replaced(emptyList(), (100 downTo 1).map { reminder(it, start + it) })
        assertEquals((1..60).toList(), next.map { it.id })
    }
}
