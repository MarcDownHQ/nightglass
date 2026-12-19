package dev.marcdown.nightglass

import androidx.media3.common.MimeTypes
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.FutureTask
import java.net.URL
import org.junit.Assert.*
import org.junit.Test

class ProviderTrackTest {
    private fun track(value: String) = ProviderTrack().apply { url = value }

    @Test
    fun keepsSubtitleAndAudioSourcesSeparate() {
        val sub = track("https://media.test/text.FR.SRT?part=file.mp3")
        assertEquals(MimeTypes.APPLICATION_SUBRIP, sub.subtitleMime())
        assertFalse(sub.isPlaylist())
        assertEquals(MimeTypes.TEXT_VTT, track("http://127.0.0.1/track.vtt").subtitleMime())
        assertEquals(MimeTypes.TEXT_SSA, track("http://media.test/en.ass").subtitleMime())
        assertEquals(MimeTypes.APPLICATION_TTML, track("http://media.test/de.ttml").subtitleMime())
        val audio = track("https://media.test/fr.m4a#text.vtt")
        assertTrue(audio.isHttp())
        assertNull(audio.subtitleMime())
        assertFalse(track("file:///audio.mp3").isHttp())
        assertNull(track("file:///text.srt").subtitleMime())
        assertTrue(track("https://media.test/audio.m3u8?x=1").isPlaylist())
        val unknown = track("https://media.test/download/42?format=vtt")
        assertEquals(MimeTypes.TEXT_VTT, unknown.subtitleMime("text/vtt; charset=utf-8"))
        assertNull(unknown.subtitleMime("audio/mpeg"))
    }

    @Test
    fun associatesProviderMetadataOnlyWithItsOwnAudioSource() {
        val audio = listOf(track("https://media.test/en.aac"), track("https://media.test/fr.mp3"))
        assertNull(mergedAudio(audio, "0:1"))
        assertSame(audio[0], mergedAudio(audio, "1:0"))
        assertSame(audio[1], mergedAudio(audio, "2:0:1"))
        assertNull(mergedAudio(audio, "3:"))
        assertNull(mergedAudio(audio, "1"))
    }
}
