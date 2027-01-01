package dev.marcdown.nightglass

import android.app.Activity
import android.app.UiModeManager
import android.content.Context
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.media.MediaDrm
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.View
import android.view.accessibility.CaptioningManager
import android.view.inputmethod.InputMethodManager
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.Lifecycle
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.util.Util
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlaybackException
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.PlayerView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class AccessArgs {
    lateinit var operation: String
}

@InvokeArg
class SetAccessArgs {
    var allowed = false
}

@InvokeArg
class EventsArgs {
    lateinit var channel: Channel
}

private const val SAMPLE_URL = "https://nightglass.marcdown.dev/sea.mp4"

@InvokeArg
class PlayArgs {
    lateinit var url: String
    var headers: Map<String, String>? = null
    var options: String? = null
    var licenseUrl: String? = null
    var manifest: String? = null
    var tracks: Array<ProviderTrack> = emptyArray()

    internal fun isSample() = url == SAMPLE_URL && headers.isNullOrEmpty() &&
        licenseUrl == null && manifest == null && tracks.isEmpty()

    internal fun playbackId(licensed: Boolean, onDenied: () -> Unit): String {
        val id = if (isSample()) SAMPLE_URL else MediaItem.DEFAULT_MEDIA_ID
        if (!playbackAllowed(licensed, id)) {
            onDenied()
            throw IllegalStateException("Unlock playback")
        }
        return id
    }
}

internal fun playbackAllowed(licensed: Boolean, mediaId: String?) = licensed || mediaId == SAMPLE_URL

/** Subtitles as mpv draws them on desktop, or null to keep the style someone turned on in Android's caption settings. */
internal fun subtitleStyle(chosenInAndroid: Boolean): CaptionStyleCompat? = if (chosenInAndroid) null else CaptionStyleCompat(
    Color.WHITE, Color.TRANSPARENT, Color.TRANSPARENT, CaptionStyleCompat.EDGE_TYPE_OUTLINE, Color.BLACK, null,
)

@InvokeArg
class CommandArgs {
    lateinit var args: Array<String>
}

@InvokeArg
class SetArgs {
    lateinit var name: String
    lateinit var value: String
}

@InvokeArg
class SeekAbsoluteArgs {
    var ms: Long = 0
}

@InvokeArg
class SpeedArgs {
    var speed: Double = 1.0
}

@InvokeArg
class UrlArgs {
    lateinit var url: String
}

@InvokeArg
class PathArgs {
    lateinit var path: String
}

@InvokeArg
class PlaceArgs {
    var x: Int = 0
    var y: Int = 0
    var w: Int = 0
    var h: Int = 0
}

@InvokeArg
class ReminderArgs {
    var id: Int = 0
    var title: String = ""
    var body: String = ""
    var at: Long = 0
    var until: Long = 0
}

@InvokeArg
class HoldRemindersArgs {
    var reminders: List<ReminderArgs> = emptyList()
}

@InvokeArg
class ImmersiveArgs {
    var on: Boolean = false
    var landscape: Boolean = false
}

private const val BACK = """(() => (window.__ngBack ? window.__ngBack() : 'leave'))()"""

/**
 * The video player of the Android TV build. The page was written for mpv: it sends mpv commands and properties and listens
 * to mpv events. This plugin takes the same ones (`play`, `command`, `set`, `place`) and sends the same events back
 * (`property`, `end-file`, `playback-restart`) from a Media3 player drawing into a surface behind the transparent webview.
 */
@TauriPlugin
class PlayerPlugin(private val activity: Activity) : Plugin(activity) {
    private val main = Handler(Looper.getMainLooper())
    private var events: Channel? = null
    private var webView: WebView? = null
    private var view: PlayerView? = null
    private var player: ExoPlayer? = null

    private val store by lazy {
        storeAccess(activity) { accessChanged() }
    }

    @Volatile
    private var licensed = false

    private val currentAllowed: Boolean
        get() = playbackAllowed(licensed || store?.owned == true, player?.currentMediaItem?.mediaId)

    private fun accessChanged(prompt: Boolean = false) {
        val blocked = !currentAllowed
        val pause = blocked && player?.playWhenReady == true
        if (pause) player?.playWhenReady = false
        webView?.evaluateJavascript("window.dispatchEvent(new Event('ng-access${if (pause || prompt) "-prompt" else ""}'))", null)
    }

    @Command
    fun setAccess(invoke: Invoke) {
        licensed = invoke.parseArgs(SetAccessArgs::class.java).allowed
        main.post { accessChanged() }
        invoke.resolve()
    }

    @Command
    fun playbackAccess(invoke: Invoke) {
        val operation = invoke.parseArgs(AccessArgs::class.java).operation
        if (operation == "identity") {
            invoke.resolve(JSObject().apply {
                put("play", BuildConfig.PLAY_STORE)
                put("started", store?.started ?: 0)
            })
            return
        }
        main.post {
            try {
                invoke.resolve(checkNotNull(store).action(operation))
            } catch (_: Exception) {
                invoke.reject("Google Play unavailable")
            }
        }
    }

    // A provider lookup or a reconnect can finish after onStop.
    private val inSight: Boolean
        get() = (activity as ComponentActivity).lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)

    private val canPlay: Boolean
        get() = currentAllowed && inSight

    private var volume = 100
    private var muted = false
    private var audioLanguage: String? = null
    private var textLanguage: String? = null
    private var sidecars: ProviderTracks? = null
    private var connections: Connections? = null
    private var lastState = Player.STATE_IDLE
    private var lastSeekable: Boolean? = null
    private var lastPaused: Boolean? = null
    private var lastTime = Double.NEGATIVE_INFINITY
    private var lastDuration = Double.NEGATIVE_INFINITY
    private var lastCache = Double.NEGATIVE_INFINITY
    private val window = Timeline.Window()
    private val clock = Standstill(3_000)
    private val picture = Standstill(4_000)
    private var pictureHangs = 0
    private var videoDecoder: String? = null

    /** Tried last for the stream playing: it hung twice on it. Read on the player's own thread. */
    @Volatile
    private var hungDecoder: String? = null

    /** mpv's track ids, 1-based per type, and what they pick in the player. */
    private class Pick(val type: String, val group: Tracks.Group, val index: Int)
    private var picks = HashMap<Pair<String, Int>, Pick>()

    private val ticker = object : Runnable {
        override fun run() {
            tick()
            main.postDelayed(this, 250)
        }
    }

    override fun load(webView: WebView) {
        this.webView = webView
        Reminders.inView = true
        store?.refresh()
        // Android WebView does not reliably forward the remote's dedicated CC key.
        webView.setOnKeyListener { _, key, event ->
            // Its keyboard closed, an editable field keeps OK to itself and opens nothing.
            if (key == KeyEvent.KEYCODE_DPAD_CENTER && typing() && !keyboardShown()) {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) showKeyboard(0)
                return@setOnKeyListener true
            }
            if (view?.isShown != true) return@setOnKeyListener false
            val button = when (key) {
                KeyEvent.KEYCODE_CAPTIONS -> "ClosedCaptionToggle"
                KeyEvent.KEYCODE_LAST_CHANNEL -> "MediaLast"
                else -> return@setOnKeyListener false
            }
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                webView.evaluateJavascript("window.dispatchEvent(new KeyboardEvent('keydown', {key:'$button'}))", null)
            }
            true
        }
        (activity as? ComponentActivity)?.onBackPressedDispatcher?.addCallback(
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    webView.evaluateJavascript(BACK) { result ->
                        when (result) {
                            "\"exit\"" -> finishTask()
                            "\"leave\"" -> {
                                player?.playWhenReady = false
                                activity.moveTaskToBack(true)
                            }
                        }
                    }
                }
            },
        )
        // The page draws edge to edge: it is told where the system bars, the cutout and the keyboard are.
        ViewCompat.setOnApplyWindowInsetsListener(activity.window.decorView) { v, insets ->
            val i = insetsJson(insets)
            webView.evaluateJavascript("window.__ngInsets && window.__ngInsets($i)", null)
            ViewCompat.onApplyWindowInsets(v, insets)
        }
        main.post {
            // Transparent page over a surface: where the page paints nothing, the video shows.
            webView.setBackgroundColor(Color.TRANSPARENT)
            val parent = webView.parent as? ViewGroup ?: return@post
            val v = PlayerView(activity).apply {
                useController = false
                resizeMode = AspectRatioFrameLayout.RESIZE_MODE_FIT
                setShutterBackgroundColor(Color.BLACK)
                val captions = activity.getSystemService(Context.CAPTIONING_SERVICE) as? CaptioningManager
                subtitleStyle(captions?.isEnabled == true)?.let { subtitleView?.setStyle(it) }
                isFocusable = false
                isFocusableInTouchMode = false
                visibility = View.GONE
            }
            parent.addView(v, 0, FrameLayout.LayoutParams(1, 1))
            view = v
        }
    }

    /**
     * Out of sight (Home, another app, the screen off), nothing keeps playing: there is no notification to stop it from.
     * Its connection closes too: a provider may allow only one, and Media3 would open it again on its own when the TV wakes.
     */
    override fun onStop(activity: AppCompatActivity) {
        foreground = false
        Reminders.inView = false
        Reminders(activity.applicationContext).tellDue()
        updateMulticast()
        view?.keepScreenOn = false
        player?.let {
            it.playWhenReady = false
            if (it.playbackState == Player.STATE_READY || it.playbackState == Player.STATE_BUFFERING) it.stop()
        }
    }

    /** Plays or moves again what `onStop` closed, where it was; live at its edge. Not what failed. */
    private fun reopen(p: ExoPlayer, move: () -> Unit = {}) {
        val closed = p.playbackState == Player.STATE_IDLE && p.mediaItemCount > 0 && p.playerError == null
        if (closed && (p.isCurrentMediaItemLive || !p.isCurrentMediaItemSeekable)) p.seekToDefaultPosition()
        move()
        if (closed) p.prepare()
    }

    private var discovering = false
    private var foreground = true

    override fun onResume(activity: AppCompatActivity) {
        foreground = true
        Reminders.inView = true
        store?.refresh()
        updateMulticast()
    }

    private fun updateMulticast() {
        if (!discovering || !foreground) {
            multicast?.release()
            multicast = null
        } else if (multicast == null) {
            val wifi = activity.applicationContext.getSystemService(Context.WIFI_SERVICE) as? android.net.wifi.WifiManager
            multicast = wifi?.createMulticastLock("Nightglass")?.apply { acquire() }
        }
    }

    private var multicast: android.net.wifi.WifiManager.MulticastLock? = null

    override fun onDestroy(activity: AppCompatActivity) {
        store?.close()
        webView = null
        multicast?.release()
        multicast = null
        main.removeCallbacks(ticker)
        view?.keepScreenOn = false
        sidecars = null
        player?.release()
        player = null
    }

    private fun send(obj: JSONObject) {
        val e = events ?: return
        e.send(JSObject(obj.toString()))
    }

    private fun property(name: String, value: Any?) {
        send(JSONObject().put("event", "property").put("name", name).put("value", value ?: JSONObject.NULL))
    }

    private fun ensurePlayer(): ExoPlayer {
        player?.let { return it }
        val renderers = DefaultRenderersFactory(activity)
            .setEnableDecoderFallback(true)
            .setMediaCodecSelector { type, secure, tunneling ->
                MediaCodecSelector.DEFAULT.getDecoderInfos(type, secure, tunneling).sortedBy { it.name == hungDecoder }
            }
            .setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_OFF)
        val p = ExoPlayer.Builder(activity, renderers)
            .setAudioAttributes(
                AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).setUsage(C.USAGE_MEDIA).build(),
                true,
            )
            .setHandleAudioBecomingNoisy(true)
            .build()
        p.addListener(listener)
        p.addAnalyticsListener(object : AnalyticsListener {
            override fun onVideoDecoderInitialized(time: AnalyticsListener.EventTime, name: String, at: Long, took: Long) {
                videoDecoder = name
            }
        })
        player = p
        view?.player = p
        applyVolume()
        main.postDelayed(ticker, 250)
        return p
    }

    private var releaseError: PlaybackException? = null

    private val listener = object : Player.Listener {
        // Android honours this only while the video surface is visible. Keep it through
        // rebuffering, and let the normal idle timeout apply on pause, error or end.
        override fun onEvents(player: Player, events: Player.Events) {
            val active = player.playbackState == Player.STATE_READY || player.playbackState == Player.STATE_BUFFERING
            view?.keepScreenOn = canPlay && active && player.playWhenReady &&
                player.playbackSuppressionReason == Player.PLAYBACK_SUPPRESSION_REASON_NONE
        }

        override fun onPlaybackStateChanged(state: Int) {
            val p = player ?: return
            when (state) {
                Player.STATE_BUFFERING -> property("paused-for-cache", true)
                Player.STATE_READY -> {
                    property("paused-for-cache", false)
                    if (lastState != Player.STATE_READY) send(JSONObject().put("event", "playback-restart"))
                    property("duration", durationSeconds(p))
                }
                Player.STATE_ENDED -> send(JSONObject().put("event", "end-file").put("reason", "eof").put("error", JSONObject.NULL))
            }
            lastState = state
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) = reportPause()

        override fun onPlayerError(error: PlaybackException) {
            if (error is ExoPlaybackException && error.type == ExoPlaybackException.TYPE_SOURCE &&
                sidecars?.retry(error, player?.currentPosition ?: 0L) == true
            ) return
            releaseError = error
            send(
                JSONObject().put("event", "end-file").put("reason", "error")
                    .put("error", "${error.errorCodeName}: ${error.cause?.message ?: error.message ?: ""}"),
            )
        }

        override fun onVideoSizeChanged(size: VideoSize) {
            property("width", Math.round(size.width * size.pixelWidthHeightRatio))
            property("height", size.height)
        }

        override fun onTracksChanged(tracks: Tracks) = reportTracks(tracks)
    }

    private fun reportPause() {
        val paused = player?.playWhenReady == false
        if (lastPaused == paused) return
        lastPaused = paused
        property("pause", paused)
    }

    private fun durationSeconds(p: ExoPlayer): Double {
        // Live streams have no duration, as in mpv.
        if (p.isCurrentMediaItemLive || p.duration == C.TIME_UNSET) return 0.0
        return p.duration / 1000.0
    }

    private fun tick() {
        val p = player ?: return
        if (p.playbackState == Player.STATE_IDLE) return
        val position = p.currentPosition
        val now = SystemClock.elapsedRealtime()
        if (clock.check(p.isPlaying, position, now)) {
            property("paused-for-cache", clock.stuck || p.playbackState == Player.STATE_BUFFERING)
        }
        val pictures = p.videoDecoderCounters?.let {
            it.ensureUpdated()
            it.renderedOutputBufferCount.toLong() + it.skippedOutputBufferCount + it.droppedBufferCount
        }
        // Some boxes have no video decoder while the video is out of sight.
        val watched = p.isPlaying && pictures != null && view?.visibility == View.VISIBLE
        if (picture.check(watched, pictures ?: 0, now) && picture.stuck) {
            reopenPicture(p)
            return
        }
        val time = position / 1000.0
        if (Math.abs(time - lastTime) >= 0.25) {
            lastTime = time
            val obj = JSONObject().put("event", "property").put("name", "time-pos").put("value", time)
            windowStartMs(p)?.let { obj.put("absolute", it + position) }
            send(obj)
        }
        val duration = durationSeconds(p)
        if (duration != lastDuration) {
            lastDuration = duration
            property("duration", duration)
        }
        if (p.isCurrentMediaItemSeekable != lastSeekable) {
            lastSeekable = p.isCurrentMediaItemSeekable
            property("seekable", lastSeekable)
        }
        val cache = p.bufferedPosition / 1000.0
        if (Math.abs(cache - lastCache) >= 1.0) {
            lastCache = cache
            property("demuxer-cache-time", cache)
        }
    }

    /**
     * The sound goes on over a frozen picture. A new decoder first, then another one. A stream that sends a picture only
     * every few seconds looks the same, so it stops there.
     */
    private fun reopenPicture(p: ExoPlayer) {
        if (++pictureHangs > 2) return
        if (pictureHangs == 2) hungDecoder = videoDecoder
        Log.w("Nightglass", "video decoder $videoDecoder stopped answering ($pictureHangs)")
        val restart = p.isCurrentMediaItemLive || !p.isCurrentMediaItemSeekable
        p.stop()
        if (restart) p.seekToDefaultPosition()
        p.prepare()
    }

    /** Live HLS with `EXT-X-PROGRAM-DATE-TIME`: where the window starts on the broadcaster's clock, in ms since the epoch. */
    private fun windowStartMs(p: ExoPlayer): Long? {
        val timeline = p.currentTimeline
        if (timeline.isEmpty) return null
        timeline.getWindow(p.currentMediaItemIndex, window)
        return window.windowStartTimeMs.takeIf { window.isLive() && it != C.TIME_UNSET }
    }

    private fun reportTracks(tracks: Tracks) {
        val list = JSONArray()
        val next = HashMap<String, Int>()
        val map = HashMap<Pair<String, Int>, Pick>()
        val languages = mutableListOf<String?>()
        var selectedLanguage: String? = null
        for (group in tracks.groups) {
            val type = when (group.type) {
                C.TRACK_TYPE_VIDEO -> "video"
                C.TRACK_TYPE_AUDIO -> "audio"
                C.TRACK_TYPE_TEXT -> "sub"
                else -> continue
            }
            val audio = if (type == "audio") mergedAudio(sidecars?.items.orEmpty(), group.mediaTrackGroup.id) else null
            for (i in 0 until group.length) {
                if (!group.isTrackSupported(i)) continue
                val format = group.getTrackFormat(i)
                val id = (next[type] ?: 0) + 1
                next[type] = id
                map[Pair(type, id)] = Pick(type, group, i)
                val item = JSONObject().put("id", id).put("type", type).put("selected", group.isTrackSelected(i))
                val language = (audio?.language ?: format.language)?.takeIf { it != "und" }
                language?.let { item.put("lang", it) }
                if (type == "audio") {
                    languages.add(language)
                    if (group.isTrackSelected(i)) selectedLanguage = language
                }
                (audio?.title ?: format.label)?.let { item.put("title", it) }
                if (type == "video") {
                    item.put("group", group.mediaTrackGroup.hashCode())
                    if (format.height > 0) item.put("demux-h", format.height)
                    if (format.frameRate > 0) item.put("demux-fps", format.frameRate.toDouble())
                    if (format.bitrate > 0) item.put("hls-bitrate", format.bitrate)
                }
                format.sampleMimeType?.substringAfter('/')?.let { item.put("codec", it) }
                if (type == "audio" && format.channelCount > 0) item.put("demux-channel-count", format.channelCount)
                list.put(item)
            }
        }
        picks = map
        property("track-list", list)
        sidecars?.preferredAudioIndex(languages, selectedLanguage, audioLanguage)?.let { pickTrack("aid", (it + 1).toString()) }
    }

    private fun applyVolume() {
        player?.volume = if (muted) 0f else volume / 100f
    }

    private fun onMain(invoke: Invoke, block: () -> Unit) {
        main.post {
            try {
                block()
                invoke.resolve()
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun setEvents(invoke: Invoke) {
        events = invoke.parseArgs(EventsArgs::class.java).channel
        invoke.resolve()
    }

    @Command
    fun play(invoke: Invoke) {
        val args = invoke.parseArgs(PlayArgs::class.java)
        onMain(invoke) {
            val mediaId = args.playbackId(licensed || store?.owned == true) {
                stopPlayback(player)
                accessChanged(prompt = true)
            }
            val headers = HashMap(args.headers ?: emptyMap())
            // Without one of its own, the name `USER_AGENT` gives in the Rust core.
            val agent = headers.remove("User-Agent")?.takeIf { it.isNotBlank() && it != "libmpv" } ?: "Nightglass"
            headers.remove("Referer")?.takeIf { it.isNotBlank() }?.let { headers["Referer"] = it }
            // One file or one endless stream: segments keep Media3's own retries.
            val whole = args.licenseUrl == null && Util.inferContentType(Uri.parse(args.url)) == C.CONTENT_TYPE_OTHER
            val held = Connections(connections).also { connections = it }
            val http = held.over(
                DefaultHttpDataSource.Factory()
                    .setUserAgent(agent)
                    .setAllowCrossProtocolRedirects(true)
                    .setConnectTimeoutMs(20_000)
                    .setReadTimeoutMs(20_000)
                    .setDefaultRequestProperties(headers),
                patient = whole,
            ) { url, outcome, ms, bytes ->
                // For the connection report only: Rust keeps it from the page.
                main.post {
                    send(JSONObject().put("event", "connection").put("url", url).put("outcome", outcome).put("ms", ms).put("bytes", bytes))
                }
            }
            val extractors = TsExtractors()
            val item = MediaItem.Builder().setUri(args.url).setMediaId(mediaId)
            args.licenseUrl?.let { license ->
                check(MediaDrm.isCryptoSchemeSupported(C.WIDEVINE_UUID)) { "ERROR_CODE_DRM_SCHEME_UNSUPPORTED" }
                // Provider URLs can be extensionless. Send the challenge through the plugin
                // even when a manifest advertises its own license URL.
                item.setMimeType(if (args.manifest == "dash") MimeTypes.APPLICATION_MPD else MimeTypes.APPLICATION_M3U8)
                item.setDrmConfiguration(
                    MediaItem.DrmConfiguration.Builder(C.WIDEVINE_UUID)
                        .setLicenseUri(license)
                        .setForceDefaultLicenseUri(true)
                        .build(),
                )
            }
            val factory = DefaultMediaSourceFactory(activity, extractors).setDataSourceFactory(http)
            if (whole) factory.setLoadErrorHandlingPolicy(StopWhenRefused())
            val primary = item.build()
            val tracks = args.tracks.filter { it.isHttp() }
            fun mediaSource(): MediaSource {
                val video = factory.createMediaSource(primary)
                val sources = sidecars?.items.orEmpty().map { track ->
                    val data = DataSource.Factory {
                        val upstream = if (args.headers.isNullOrEmpty()) http.createDataSource() else
                            TrackDataSource(java.net.URL(track.url), headers + ("User-Agent" to agent))
                        IdentifiedTrackSource(track, upstream)
                    }
                    val sidecar = MediaItem.fromUri(track.url)
                    if (track.isPlaylist()) {
                        DefaultMediaSourceFactory(activity, extractors).setDataSourceFactory(data).createMediaSource(sidecar)
                    } else {
                        ProgressiveMediaSource.Factory(data, track.extractors(extractors)).createMediaSource(sidecar)
                    }
                }
                return if (sources.isEmpty()) video else MergingMediaSource(video, *sources.toTypedArray())
            }

            // Per-file options, written as mpv's: `start=93,aid=auto,sid=no`.
            val options = (args.options ?: "").split(',').filter { it.contains('=') }.associate {
                it.substringBefore('=') to it.substringAfter('=')
            }
            val p = ensurePlayer()
            editParameters {
                it.clearOverrides()
                    .setPreferredAudioLanguage(audioLanguage)
                    .setPreferredTextLanguage(textLanguage)
                    .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, options["sid"] == "no")
            }
            sidecars = if (tracks.isEmpty()) null else ProviderTracks(tracks) { position ->
                picks.clear()
                p.setMediaSource(mediaSource(), position)
                p.prepare()
            }
            picks.clear()
            pictureHangs = 0
            hungDecoder = null
            lastState = Player.STATE_IDLE
            lastTime = Double.NEGATIVE_INFINITY
            lastDuration = Double.NEGATIVE_INFINITY
            lastCache = Double.NEGATIVE_INFINITY
            val start = options["start"]?.toDoubleOrNull()
            val source = mediaSource()
            if (start != null && start > 0) p.setMediaSource(source, (start * 1000).toLong()) else p.setMediaSource(source)
            // A reconnect that ends out of sight opens when it plays.
            if (inSight) p.prepare()
            p.playWhenReady = canPlay
            lastSeekable = null
            lastPaused = null
            reportPause()
            property("cache-start", 0.0)
        }
    }

    private fun stopPlayback(p: ExoPlayer?) {
        p?.stop()
        p?.clearMediaItems()
        sidecars = null
        picks.clear()
        lastState = Player.STATE_IDLE
        property("track-list", JSONArray())
    }

    @Command
    fun command(invoke: Invoke) {
        val args = invoke.parseArgs(CommandArgs::class.java).args
        onMain(invoke) {
            val p = player
            if (args.firstOrNull() == "cycle" && args.getOrNull(1) == "pause" && !currentAllowed) accessChanged(true)
            when (args.firstOrNull()) {
                "discover", "undiscover" -> {
                    discovering = args.first() == "discover"
                    updateMulticast()
                }
                "release" -> {
                    checkNotNull(p)
                    main.removeCallbacks(ticker)
                    view?.keepScreenOn = false
                    releaseError = null
                    view?.player = null
                    p.stop()
                    p.clearMediaItems()
                    p.release()
                    player = null
                    sidecars = null
                    picks.clear()
                    lastState = Player.STATE_IDLE
                    property("track-list", JSONArray())
                    releaseError?.let { throw it }
                }
                "stop" -> stopPlayback(p)
                "cycle" -> if (args.getOrNull(1) == "pause" && p != null) {
                    p.playWhenReady = canPlay && !p.playWhenReady
                    if (p.playWhenReady) reopen(p)
                    reportPause()
                }
                "seek" -> if (p != null && p.isCurrentMediaItemSeekable) {
                    val amount = (args.getOrNull(1)?.toDoubleOrNull() ?: 0.0) * 1000
                    val mode = args.getOrNull(2) ?: "relative"
                    reopen(p) {
                        val target = if (mode.startsWith("absolute")) amount else p.currentPosition + amount
                        p.seekTo(Math.max(0.0, target).toLong())
                    }
                }
            }
        }
    }

    @Command
    fun seekAbsolute(invoke: Invoke) {
        val ms = invoke.parseArgs(SeekAbsoluteArgs::class.java).ms
        onMain(invoke) {
            val p = player ?: throw IllegalStateException("Nothing is playing.")
            val start = windowStartMs(p) ?: throw IllegalStateException("No absolute position in this stream.")
            reopen(p) { p.seekTo(Math.max(0L, ms - start)) }
        }
    }

    @Command
    fun speed(invoke: Invoke) {
        val speed = invoke.parseArgs(SpeedArgs::class.java).speed
        onMain(invoke) { player?.setPlaybackSpeed(speed.toFloat()) }
    }

    @Command
    fun set(invoke: Invoke) {
        val args = invoke.parseArgs(SetArgs::class.java)
        onMain(invoke) {
            when (args.name) {
                "volume" -> {
                    volume = args.value.toDoubleOrNull()?.toInt()?.coerceIn(0, 100) ?: volume
                    applyVolume()
                }
                "mute" -> {
                    muted = args.value == "yes"
                    applyVolume()
                }
                "pause" -> player?.let {
                    if (args.value != "yes" && !currentAllowed) accessChanged(true)
                    it.playWhenReady = canPlay && args.value != "yes"
                    if (it.playWhenReady) reopen(it)
                    reportPause()
                }
                "vid", "aid", "sid" -> pickTrack(args.name, args.value)
                "alang" -> {
                    audioLanguage = args.value.ifBlank { null }
                    editParameters { it.setPreferredAudioLanguage(audioLanguage) }
                }
                "slang" -> {
                    textLanguage = args.value.ifBlank { null }
                    editParameters { it.setPreferredTextLanguage(textLanguage) }
                }
                "stream-record" -> if (args.value.isNotEmpty()) throw IllegalStateException("Recording is not available on Android TV.")
            }
        }
    }

    private fun editParameters(change: (androidx.media3.common.TrackSelectionParameters.Builder) -> Unit) {
        val p = player ?: return
        p.trackSelectionParameters = p.trackSelectionParameters.buildUpon().also(change).build()
    }

    private fun pickTrack(name: String, value: String) {
        val type = when (name) {
            "vid" -> "video"
            "aid" -> "audio"
            else -> "sub"
        }
        if (type == "video" && value == "auto") {
            return editParameters { it.clearOverridesOfType(C.TRACK_TYPE_VIDEO) }
        }
        if (type == "sub" && value == "no") {
            return editParameters { it.clearOverridesOfType(C.TRACK_TYPE_TEXT).setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true) }
        }
        val id = value.toIntOrNull() ?: return
        val pick = picks[Pair(type, id)] ?: return
        if (type == "audio") sidecars?.audioPicked()
        editParameters {
            it.setOverrideForType(TrackSelectionOverride(pick.group.mediaTrackGroup, pick.index))
            if (type == "sub") it.setTrackTypeDisabled(C.TRACK_TYPE_TEXT, false)
        }
    }

    @Command
    fun migration(invoke: Invoke) {
        val args = invoke.parseArgs(MigrationArgs::class.java)
        Thread {
            try {
                invoke.resolve(migrate(activity, args))
            } catch (_: Exception) {
                invoke.reject("Could not copy Nightglass data.")
            }
        }.start()
    }

    /** Some Android TV builds ship a placeholder which only displays a "no app" toast. */
    private fun hasPicker(action: String, mime: String): Boolean {
        val pick = android.content.Intent(action).addCategory(android.content.Intent.CATEGORY_OPENABLE).setType(mime)
        return activity.packageManager.queryIntentActivities(pick, PackageManager.MATCH_DEFAULT_ONLY)
            .any { it.activityInfo.packageName != "com.google.android.tv.frameworkpackagestubs" }
    }

    @Command
    fun pluginInbox(invoke: Invoke) {
        try {
            val result = JSObject()
                .put("picker", hasPicker(android.content.Intent.ACTION_GET_CONTENT, "*/*"))
                .put("savePicker", hasPicker(android.content.Intent.ACTION_CREATE_DOCUMENT, "application/json"))
            val dir = activity.getExternalFilesDir(android.os.Environment.DIRECTORY_DOWNLOADS)
            result.put("settingsFile", dir?.resolve("nightglass-settings.json")?.isFile == true)
            if (dir != null) {
                val files = dir.listFiles()?.filter { it.isFile && it.extension == "wasm" }?.map { it.name }?.sorted()
                result.put("dir", dir.absolutePath)
                result.put("files", JSONArray(files.orEmpty()))
            }
            invoke.resolve(result)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Cannot read the plugin folder")
        }
    }

    /** Document providers often return an opaque ID, even for files in Downloads. */
    @Command
    fun documentName(invoke: Invoke) {
        try {
            val uri = android.net.Uri.parse(invoke.parseArgs(UrlArgs::class.java).url)
            require(uri.scheme == "content")
            val column = android.provider.OpenableColumns.DISPLAY_NAME
            val name = activity.contentResolver.query(uri, arrayOf(column), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
            if (name.isNullOrBlank()) invoke.reject("Missing document name")
            else invoke.resolve(JSObject().put("name", name))
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Cannot read this document")
        }
    }

    @Command
    fun openSupport(invoke: Invoke) {
        val args = invoke.parseArgs(UrlArgs::class.java)
        onMain(invoke) {
            require(args.url.startsWith("mailto:support@marcdown.dev?subject=Nightglass%20"))
            activity.startActivity(android.content.Intent(android.content.Intent.ACTION_SENDTO, android.net.Uri.parse(args.url)))
        }
    }

    /** A web address in the system's own app: a YouTube trailer opens the YouTube app on a TV. */
    @Command
    fun openUrl(invoke: Invoke) {
        val args = invoke.parseArgs(UrlArgs::class.java)
        onMain(invoke) {
            val intent = android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(args.url))
                .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
        }
    }

    /** Only a sideloaded copy updates itself: a store keeps its own installs current. */
    @Command
    fun updateSource(invoke: Invoke) {
        if (BuildConfig.PLAY_STORE) {
            invoke.resolve(JSObject().put("manual", false))
            return
        }
        val pm = activity.packageManager
        val name = activity.packageName
        val installer = try {
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) pm.getInstallSourceInfo(name).installingPackageName
            else @Suppress("DEPRECATION") pm.getInstallerPackageName(name)
        } catch (e: Exception) {
            null
        }
        val manual = installer == null || installer == name || installer == "com.android.shell" || installer.endsWith(".packageinstaller")
        val arm = android.os.Build.SUPPORTED_ABIS.firstOrNull()?.startsWith("arm") == true
        val abi = when {
            !arm -> null
            android.os.Process.is64Bit() -> "aarch64"
            else -> "armv7"
        }
        val result = JSObject().put("manual", manual && name == "dev.marcdown.nightglass")
        if (abi != null) result.put("abi", abi)
        invoke.resolve(result)
    }

    @Command
    fun installApk(invoke: Invoke) {
        if (BuildConfig.PLAY_STORE) {
            invoke.reject("install-blocked")
            return
        }
        val file = java.io.File(invoke.parseArgs(PathArgs::class.java).path).canonicalFile
        onMain(invoke) {
            val updates = java.io.File(activity.cacheDir.canonicalFile, "updates")
            require(file.parentFile == updates && file.isFile && file.name in setOf("nightglass-aarch64.apk", "nightglass-armv7.apk"))
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O && !activity.packageManager.canRequestPackageInstalls()) {
                val uri = android.net.Uri.parse("package:${activity.packageName}")
                val intent = android.content.Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, uri)
                    .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                try {
                    activity.startActivity(intent)
                } catch (e: android.content.ActivityNotFoundException) {
                    throw IllegalStateException("install-blocked")
                }
                throw IllegalStateException("install-permission")
            }
            val uri = androidx.core.content.FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
            val intent = android.content.Intent(android.content.Intent.ACTION_VIEW)
                .setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
        }
    }

    /** In CSS pixels, which a webview at its default zoom makes the size of a dp. */
    private fun insetsJson(insets: WindowInsetsCompat?): JSONObject {
        val d = activity.resources.displayMetrics.density
        val bars = insets?.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val keyboard = insets?.getInsets(WindowInsetsCompat.Type.ime())?.bottom ?: 0
        return JSONObject()
            .put("top", (bars?.top ?: 0) / d)
            .put("right", (bars?.right ?: 0) / d)
            .put("bottom", (bars?.bottom ?: 0) / d)
            .put("left", (bars?.left ?: 0) / d)
            .put("keyboard", keyboard / d)
            // A keyboard that floats covers no edge.
            .put("typing", insets?.isVisible(WindowInsetsCompat.Type.ime()) == true)
    }

    /** What the page lays itself out for: a television driven by a remote, or a touch screen, and the screen's edges. */
    @Command
    fun device(invoke: Invoke) {
        val mode = (activity.getSystemService(Context.UI_MODE_SERVICE) as? UiModeManager)?.currentModeType
        val pm = activity.packageManager
        val tv = mode == Configuration.UI_MODE_TYPE_TELEVISION ||
            pm.hasSystemFeature(PackageManager.FEATURE_LEANBACK) ||
            !pm.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN)
        main.post {
            // The first direction key should move the page cursor, not enter the WebView.
            if (tv) webView?.requestFocus()
            val insets = insetsJson(ViewCompat.getRootWindowInsets(activity.window.decorView))
            invoke.resolve(JSObject().put("tv", tv).put("play", BuildConfig.PLAY_STORE).put("insets", JSObject(insets.toString())))
        }
    }

    private fun finishTask() {
        player?.playWhenReady = false
        activity.finishAndRemoveTask()
    }

    @Command
    fun exitApp(invoke: Invoke) {
        onMain(invoke) { finishTask() }
    }

    /** What Android tells while the page is away, in place of what it had. */
    @Command
    fun holdReminders(invoke: Invoke) {
        val args = invoke.parseArgs(HoldRemindersArgs::class.java)
        Reminders(activity.applicationContext).hold(args.reminders.map { Upcoming(it.id, it.title, it.body, it.at, it.until) })
        invoke.resolve()
    }

    /** The phone's full-screen player: the system bars out of the way and, with `landscape`, the screen turned. */
    @Command
    fun immersive(invoke: Invoke) {
        val args = invoke.parseArgs(ImmersiveArgs::class.java)
        onMain(invoke) {
            val controller = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
            if (args.on) {
                controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                controller.hide(WindowInsetsCompat.Type.systemBars())
            } else {
                controller.show(WindowInsetsCompat.Type.systemBars())
            }
            activity.requestedOrientation =
                if (args.on && args.landscape) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    /** The page just made the focused field editable: the WebView connects it to the keyboard a moment later. */
    @Command
    fun showKeyboard(invoke: Invoke) {
        onMain(invoke) { showKeyboard(20) }
    }

    private val keyboard get() = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager

    /** An editable field of the page is connected to the keyboard, shown or not. */
    private fun typing() = webView?.let { keyboard.isActive(it) } == true && keyboard.isAcceptingText

    private fun keyboardShown() =
        ViewCompat.getRootWindowInsets(activity.window.decorView)?.isVisible(WindowInsetsCompat.Type.ime()) == true

    private fun showKeyboard(tries: Int) {
        val page = webView ?: return
        if (typing()) keyboard.showSoftInput(page, 0)
        else if (tries > 0) main.postDelayed({ showKeyboard(tries - 1) }, 50)
    }

    @Command
    fun place(invoke: Invoke) {
        val a = invoke.parseArgs(PlaceArgs::class.java)
        onMain(invoke) {
            val v = view ?: return@onMain
            if (a.w <= 0 || a.h <= 0) {
                v.visibility = View.GONE
                return@onMain
            }
            val lp = (v.layoutParams as? FrameLayout.LayoutParams) ?: FrameLayout.LayoutParams(a.w, a.h)
            lp.width = a.w
            lp.height = a.h
            lp.leftMargin = a.x
            lp.topMargin = a.y
            lp.gravity = android.view.Gravity.TOP or android.view.Gravity.START
            v.layoutParams = lp
            v.visibility = View.VISIBLE
        }
    }
}
