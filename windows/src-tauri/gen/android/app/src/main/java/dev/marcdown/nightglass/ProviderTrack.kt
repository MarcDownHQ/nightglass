package dev.marcdown.nightglass

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpUtil
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.text.DefaultSubtitleParserFactory
import androidx.media3.extractor.text.SubtitleExtractor
import app.tauri.annotation.InvokeArg
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL

@InvokeArg
class ProviderTrack {
    lateinit var url: String
    var language: String? = null
    var title: String? = null

    fun isHttp() = url.startsWith("https://") || url.startsWith("http://")

    private fun extension(): String {
        if (!isHttp()) return ""
        return url.substringBefore('?').substringBefore('#').substringAfterLast('/').substringAfterLast('.', "").lowercase()
    }

    fun subtitleMime(contentType: String? = null): String? = when (extension()) {
        "srt" -> MimeTypes.APPLICATION_SUBRIP
        "vtt", "webvtt" -> MimeTypes.TEXT_VTT
        "ssa", "ass" -> MimeTypes.TEXT_SSA
        "ttml", "dfxp" -> MimeTypes.APPLICATION_TTML
        else -> when (contentType?.substringBefore(';')?.trim()?.lowercase()) {
            "text/vtt" -> MimeTypes.TEXT_VTT
            "application/x-subrip", "text/srt" -> MimeTypes.APPLICATION_SUBRIP
            "text/x-ssa", "text/x-ass" -> MimeTypes.TEXT_SSA
            "application/ttml+xml" -> MimeTypes.APPLICATION_TTML
            else -> null
        }
    }

    fun isPlaylist() = extension() == "m3u8"

    fun extractors(defaults: ExtractorsFactory) = object : ExtractorsFactory by defaults {
        override fun createExtractors(uri: Uri, responseHeaders: Map<String, List<String>>): Array<Extractor> {
            val contentType = responseHeaders.entries.find { it.key.equals("Content-Type", true) }?.value?.firstOrNull()
            val mime = subtitleMime(contentType) ?: return defaults.createExtractors(uri, responseHeaders)
            val format = Format.Builder().setSampleMimeType(mime).setLanguage(language).setLabel(title).build()
            return arrayOf(SubtitleExtractor(DefaultSubtitleParserFactory().create(format), format))
        }
    }
}

// Media3 MergingMediaPeriod prefixes group IDs with the child index. Child zero is the main video.
internal fun mergedAudio(audio: List<ProviderTrack>, groupId: String): ProviderTrack? {
    val index = groupId.substringBefore(':', "").toIntOrNull() ?: return null
    return audio.getOrNull(index - 1)
}

internal class TrackFailure(val track: ProviderTrack, cause: IOException) : IOException("Provider track failed", cause)

internal class IdentifiedTrackSource(
    private val track: ProviderTrack,
    private val upstream: DataSource,
) : DataSource by upstream {
    private inline fun <T> identify(load: () -> T): T = try {
        load()
    } catch (e: IOException) {
        throw TrackFailure(track, e)
    }

    override fun open(dataSpec: DataSpec) = identify { upstream.open(dataSpec) }
    override fun read(buffer: ByteArray, offset: Int, length: Int) = identify { upstream.read(buffer, offset, length) }
}

internal class ProviderTracks(
    tracks: List<ProviderTrack>,
    private val reopen: (Long) -> Unit,
) {
    var items = tracks
        private set
    private var preferAudio = items.any { it.language != null }

    fun audioPicked() {
        preferAudio = false
    }

    fun preferredAudioIndex(languages: List<String?>, selected: String?, preferred: String?): Int? {
        if (!preferAudio || languages.isEmpty()) return null
        preferAudio = false
        if (preferred.isNullOrBlank() || preferred.equals(selected, true)) return null
        return languages.indexOfFirst { preferred.equals(it, true) }.takeIf { it >= 0 }
    }

    fun retry(error: Throwable, position: Long): Boolean {
        val failed = generateSequence(error) { it.cause }.filterIsInstance<TrackFailure>().firstOrNull()?.track ?: return false
        if (failed !in items) return false
        items = items - failed
        preferAudio = items.any { it.language != null }
        reopen(position)
        return true
    }
}

// The provider authorizes its own track URL. Media3's default HTTP source repeats all headers on redirects.
internal fun trackConnection(track: URL, request: URL, headers: Map<String, String>, range: String?): HttpURLConnection {
    fun URL.portNumber() = if (port == -1) defaultPort else port
    var url = request
    repeat(10) {
        if (url.protocol != "http" && url.protocol != "https") throw IOException("Unsupported track URL")
        val connection = url.openConnection() as HttpURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.connectTimeout = 20_000
            connection.readTimeout = 20_000
            if (url.protocol == track.protocol && url.host.equals(track.host, true) && url.portNumber() == track.portNumber()) {
                headers.forEach { (key, value) -> connection.setRequestProperty(key, value) }
            }
            connection.setRequestProperty("Accept-Encoding", "identity")
            range?.let { connection.setRequestProperty("Range", it) }
            when (val code = connection.responseCode) {
                in 200..299 -> return connection
                301, 302, 303, 307, 308 -> url = URL(url, connection.getHeaderField("Location") ?: throw IOException("Missing redirect"))
                else -> throw IOException("Track request failed ($code)")
            }
        } catch (e: Exception) {
            connection.disconnect()
            throw e
        }
        connection.disconnect()
    }
    throw IOException("Too many track redirects")
}

internal class TrackDataSource(private val track: URL, private val headers: Map<String, String>) : BaseDataSource(true) {
    private var connection: HttpURLConnection? = null
    private var input: InputStream? = null
    private var remaining = 0L

    override fun open(dataSpec: DataSpec): Long {
        transferInitializing(dataSpec)
        val range = HttpUtil.buildRangeRequestHeader(dataSpec.position, dataSpec.length)
        val http = trackConnection(track, URL(dataSpec.uri.toString()), headers + dataSpec.httpRequestHeaders, range)
        connection = http
        val stream = http.inputStream
        input = stream
        transferStarted(dataSpec)
        val skip = if (http.responseCode == 200) dataSpec.position else 0L
        var left = skip
        while (left > 0) {
            val n = stream.skip(left)
            if (n <= 0) throw EOFException()
            left -= n
        }
        remaining = if (dataSpec.length != C.LENGTH_UNSET.toLong()) dataSpec.length
            else http.contentLengthLong.takeIf { it >= skip }?.minus(skip) ?: C.LENGTH_UNSET.toLong()
        return remaining
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (remaining == 0L) return C.RESULT_END_OF_INPUT
        val count = if (remaining < 0) length else minOf(length.toLong(), remaining).toInt()
        val n = checkNotNull(input).read(buffer, offset, count)
        if (n > 0) {
            if (remaining > 0) remaining -= n
            bytesTransferred(n)
        }
        return n
    }

    override fun getUri() = connection?.let { Uri.parse(it.url.toString()) }
    override fun getResponseHeaders() = connection?.headerFields?.filterKeys { !it.isNullOrEmpty() }.orEmpty()

    override fun close() {
        try {
            input?.close()
        } finally {
            connection?.disconnect()
            connection = null
            if (input != null) transferEnded()
            input = null
        }
    }
}
