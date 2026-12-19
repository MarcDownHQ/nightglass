package dev.marcdown.nightglass

import androidx.media3.common.MimeTypes
import app.tauri.annotation.InvokeArg

@InvokeArg
class ProviderTrack {
    lateinit var url: String
    var language: String? = null
    var title: String? = null

    private fun extension(): String {
        if (!url.startsWith("https://") && !url.startsWith("http://")) return ""
        return url.substringBefore('?').substringBefore('#').substringAfterLast('/').substringAfterLast('.', "").lowercase()
    }

    fun subtitleMime(): String? = when (extension()) {
        "srt" -> MimeTypes.APPLICATION_SUBRIP
        "vtt", "webvtt" -> MimeTypes.TEXT_VTT
        "ssa", "ass" -> MimeTypes.TEXT_SSA
        "ttml", "dfxp" -> MimeTypes.APPLICATION_TTML
        else -> null
    }

    fun isAudio(): Boolean = when (extension()) {
        "m4a", "aac", "mp3", "ogg", "opus", "flac", "wav", "ac3", "eac3", "mka", "mp4", "webm", "m3u8" -> true
        else -> false
    }
}

// Media3 MergingMediaPeriod prefixes group IDs with the child index. Child zero is the main video.
internal fun mergedAudio(audio: List<ProviderTrack>, groupId: String): ProviderTrack? {
    val index = groupId.substringBefore(':', "").toIntOrNull() ?: return null
    return audio.getOrNull(index - 1)
}
