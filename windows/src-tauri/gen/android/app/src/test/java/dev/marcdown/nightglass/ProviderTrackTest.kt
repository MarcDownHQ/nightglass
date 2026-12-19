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

    @Test
    fun selectsAnUntaggedSidecarByItsProviderLanguageOnce() {
        val audio = listOf(track("https://media.test/fr.mp3").apply { language = "fr" })
        val languages = listOf("en", mergedAudio(audio, "1:0")?.language)
        val tracks = ProviderTracks(audio) {}
        assertEquals(1, tracks.preferredAudioIndex(languages, "en", "fr"))
        assertNull(tracks.preferredAudioIndex(languages, "en", "fr"))
        val manual = ProviderTracks(audio) {}
        manual.audioPicked()
        assertNull(manual.preferredAudioIndex(languages, "en", "fr"))
        assertNull(ProviderTracks(audio) {}.preferredAudioIndex(languages, "fr", "fr"))
    }

    private fun server() = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).apply { soTimeout = 5000 }

    private fun ServerSocket.serve(vararg responses: String) = FutureTask {
        responses.map { response ->
            accept().use { socket ->
                socket.soTimeout = 5000
                val lines = socket.getInputStream().bufferedReader().lineSequence().takeWhile { it.isNotEmpty() }.toList()
                socket.getOutputStream().write("HTTP/1.1 $response\r\nConnection: close\r\nContent-Length: 0\r\n\r\n".toByteArray())
                lines.joinToString("\n").lowercase()
            }
        }
    }.also { Thread(it).start() }

    @Test
    fun sendsProviderHeadersOnlyToTheDeclaredOrigin() {
        server().use { first ->
            server().use { second ->
                val origin = URL("http://127.0.0.1:${first.localPort}/track")
                val other = URL("http://127.0.0.1:${second.localPort}/sub")
                val headers = mapOf("Authorization" to "test", "Cookie" to "a=b", "X-Access" to "x")
                val trusted = first.serve("302 Found\r\nLocation: /next", "307 Temporary Redirect\r\nLocation: $other")
                val untrusted = second.serve("204 No Content", "204 No Content")
                trackConnection(origin, origin, headers, null).disconnect()
                trackConnection(origin, other, headers, null).disconnect()
                for (key in headers.keys) {
                    assertTrue(trusted.get().all { it.contains("${key.lowercase()}:") })
                    assertFalse(untrusted.get().any { it.contains("${key.lowercase()}:") })
                }
            }
        }
    }

    @Test
    fun failedOptionalPlaylistRetriesThePrimaryOnceAtTheSamePosition() {
        server().use { server ->
            val expired = URL("http://127.0.0.1:${server.localPort}/expired.m3u8")
            val starts = mutableListOf<Long>()
            val tracks = ProviderTracks(listOf(track(expired.toString()))) { starts.add(it) }
            val request = server.serve("403 Forbidden")
            assertThrows(IOException::class.java) { trackConnection(expired, expired, emptyMap(), null) }
            assertTrue(request.get().single().contains("/expired.m3u8"))
            val failure = TrackFailure(tracks.items.single(), IOException())
            assertTrue(tracks.retry(failure, 12345))
            assertTrue(tracks.items.isEmpty())
            assertFalse(tracks.retry(failure, 0))
            assertEquals(listOf(12345L), starts)
        }
    }

    @Test
    fun failedExtensionlessCaptionsKeepTheOnlyAudioAndItsLanguage() {
        val audio = track("https://media.test/audio.m4a").apply { language = "fr" }
        val captions = track("https://media.test/captions/42")
        val starts = mutableListOf<Long>()
        val tracks = ProviderTracks(listOf(captions, audio)) { starts.add(it) }
        val failure = IOException(TrackFailure(captions, IOException("HTTP 403")))
        assertFalse(tracks.retry(IOException("Main stream"), 0))
        assertTrue(tracks.retry(failure, 12000))
        assertEquals(listOf(audio), tracks.items)
        assertSame(audio, mergedAudio(tracks.items, "1:0"))
        assertEquals(0, tracks.preferredAudioIndex(listOf("fr"), null, "fr"))
        assertFalse(tracks.retry(failure, 0))
        assertFalse(tracks.retry(TrackFailure(track(captions.url), IOException()), 0))
        assertEquals(listOf(12000L), starts)
    }
}
