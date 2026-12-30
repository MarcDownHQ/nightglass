package dev.marcdown.nightglass

import android.graphics.Color
import androidx.media3.ui.CaptionStyleCompat
import org.junit.Assert.*
import org.junit.Test

class SubtitleStyleTest {
    @Test
    fun subtitlesAreWhiteAndOutlinedWithNothingBehindThem() {
        val style = subtitleStyle(chosenInAndroid = false)!!
        assertEquals(Color.WHITE, style.foregroundColor)
        assertEquals(Color.TRANSPARENT, style.backgroundColor)
        assertEquals(Color.TRANSPARENT, style.windowColor)
        assertEquals(CaptionStyleCompat.EDGE_TYPE_OUTLINE, style.edgeType)
        assertEquals(Color.BLACK, style.edgeColor)
    }

    @Test
    fun aStyleTurnedOnInAndroidIsKept() = assertNull(subtitleStyle(chosenInAndroid = true))
}
