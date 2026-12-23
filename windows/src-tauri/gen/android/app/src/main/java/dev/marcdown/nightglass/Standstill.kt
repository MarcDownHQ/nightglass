package dev.marcdown.nightglass

/**
 * Tells that something meant to move while a player plays stands still: its position, or its count of pictures. An audio
 * output or a video decoder that stops answering raises neither an error nor buffering.
 */
internal class Standstill(private val afterMs: Long) {
    var stuck = false
        private set
    private var value = 0L
    private var since = 0L
    private var watching = false

    /** True when `stuck` changed. */
    fun check(playing: Boolean, value: Long, now: Long): Boolean {
        if (!playing || !watching || value != this.value) since = now
        watching = playing
        this.value = value
        val next = playing && now - since >= afterMs
        if (next == stuck) return false
        stuck = next
        return true
    }
}
