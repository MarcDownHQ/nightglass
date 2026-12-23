package dev.marcdown.nightglass

import android.net.Uri
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory.FLAG_ALLOW_NON_IDR_KEYFRAMES
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory.FLAG_DETECT_ACCESS_UNITS
import androidx.media3.extractor.ts.TsExtractor

private const val PACKET = 188

/**
 * Media3 finds the pictures of an H.264 transport stream by their delimiters. Without delimiters it has to detect them,
 * and detecting them in a stream that has delimiters cuts each picture in two: some hardware decoders then freeze after
 * a few pictures.
 */
internal class TsExtractors : ExtractorsFactory {
    private val delimited = DefaultExtractorsFactory().setTsExtractorFlags(FLAG_ALLOW_NON_IDR_KEYFRAMES)
    private val detected = DefaultExtractorsFactory()
        .setTsExtractorFlags(FLAG_ALLOW_NON_IDR_KEYFRAMES or FLAG_DETECT_ACCESS_UNITS)

    override fun createExtractors() = createExtractors(Uri.EMPTY, emptyMap())

    override fun createExtractors(uri: Uri, responseHeaders: Map<String, List<String>>): Array<Extractor> =
        delimited.createExtractors(uri, responseHeaders).flatMap { extractor ->
            if (extractor !is TsExtractor) listOf(extractor)
            else listOf(Undelimited(detected.createExtractors(uri, responseHeaders).first { it is TsExtractor }), extractor)
        }.toTypedArray()

    private class Undelimited(private val ts: Extractor) : Extractor by ts {
        override fun sniff(input: ExtractorInput): Boolean {
            if (!ts.sniff(input)) return false
            input.resetPeekPosition()
            return lacksDelimiters { bytes, offset, length -> input.peekFully(bytes, offset, length, true) }
        }
    }
}

/** True for H.264 without a delimiter in its first pictures. `peek` fills part of an array, or returns false at the end. */
internal fun lacksDelimiters(peek: (ByteArray, Int, Int) -> Boolean): Boolean {
    val packet = ByteArray(PACKET)
    fun byte(at: Int) = if (at < PACKET) packet[at].toInt() and 0xff else 0
    fun number(at: Int, mask: Int) = (byte(at) and mask shl 8) or byte(at + 1)
    var video = -1
    var pictures = 0
    repeat(8_000) {
        if (!peek(packet, 0, PACKET)) return false
        while (byte(0) != 0x47) {
            val sync = packet.indexOf(0x47).takeIf { it > 0 } ?: PACKET
            packet.copyInto(packet, 0, sync)
            if (!peek(packet, PACKET - sync, sync)) return false
        }
        if (byte(3) and 0x10 == 0) return@repeat
        val starts = byte(1) and 0x40 != 0
        val payload = 4 + if (byte(3) and 0x20 != 0) 1 + byte(4) else 0
        if (video < 0) {
            val table = payload + 1 + byte(payload)
            if (!starts || byte(table) != 2 || byte(table + 1) and 0xf0 != 0xb0) return@repeat
            val end = minOf(table + number(table + 1, 0x0f) - 1, PACKET)
            var stream = table + 12 + number(table + 10, 0x0f)
            while (stream < end && byte(stream) != 0x1b) stream += 5 + number(stream + 3, 0x0f)
            if (stream >= end) return false
            video = number(stream + 1, 0x1f)
        } else if (number(1, 0x1f) == video) {
            if (starts && ++pictures > 3) return true
            for (at in payload..PACKET - 4) {
                if (byte(at) == 0 && byte(at + 1) == 0 && byte(at + 2) == 1 && byte(at + 3) == 9) return false
            }
        }
    }
    return false
}
