package dev.marcdown.nightglass

import org.junit.Assert.*
import org.junit.Test

class TsExtractorsTest {
    private fun packet(pid: Int, starts: Boolean, vararg payload: Int) = ByteArray(188) { 0xff.toByte() }.also {
        it[0] = 0x47
        it[1] = ((if (starts) 0x40 else 0) or (pid shr 8)).toByte()
        it[2] = pid.toByte()
        it[3] = 0x10
        payload.forEachIndexed { at, value -> it[4 + at] = value.toByte() }
    }

    private fun table(vararg streams: Pair<Int, Int>): ByteArray {
        val entries = streams.flatMap { (type, pid) -> listOf(type, 0xe0 or (pid shr 8), pid and 0xff, 0xf0, 0) }
        return packet(0x100, true, 0, 2, 0xb0, 13 + entries.size, 0, 1, 0xc1, 0, 0, 0xe1, 1, 0xf0, 0, *entries.toIntArray(), 0, 0, 0, 0)
    }

    private fun picture(pid: Int, vararg units: Int) =
        packet(pid, true, 0, 0, 1, 0xe0, 0, 0, 0x80, 0, 0, *units.flatMap { listOf(0, 0, 0, 1, it, 0xf0) }.toIntArray())

    private var read = 0

    private fun lacks(vararg packets: ByteArray, before: Int = 0): Boolean {
        val bytes = packets.fold(ByteArray(before) { 1 }) { all, next -> all + next }
        read = 0
        return lacksDelimiters { into, offset, length ->
            if (read + length > bytes.size) false
            else {
                bytes.copyInto(into, offset, read, read + length)
                read += length
                true
            }
        }
    }

    private val video = table(0x0f to 0x102, 0x1b to 0x101)

    @Test
    fun delimitersAreFoundWhereverTheStreamIsJoined() {
        val marked = Array(5) { picture(0x101, 9, 0x41) }
        assertFalse(lacks(video, *marked))
        assertFalse(lacks(packet(0x101, false, 0, 0, 1, 1), video, picture(0x101, 1), *marked, before = 50))
    }

    @Test
    fun picturesWithoutDelimitersHaveToBeDetected() {
        val bare = Array(5) { picture(0x101, 0x67, 0x68, 0x65) }
        assertTrue(lacks(video, *bare))
        assertTrue(lacks(video, *bare, before = 50))
        assertTrue(lacks(video, *Array(5) { picture(0x102, 9) }, *bare))
        assertFalse(lacks(video, *bare.take(2).toTypedArray()))
    }

    @Test
    fun aStreamWithoutThisVideoIsNotReadFurther() {
        assertFalse(lacks(table(0x0f to 0x102), *Array(50) { picture(0x102, 0x41) }))
        assertEquals(188, read)
        assertFalse(lacks(table(0x24 to 0x101), *Array(50) { picture(0x101, 0x46) }))
        assertEquals(188, read)
    }

    @Test
    fun brokenDataEnds() {
        assertFalse(lacks(ByteArray(2_000)))
        assertFalse(lacks(ByteArray(2_000) { 0x47 }))
    }
}
