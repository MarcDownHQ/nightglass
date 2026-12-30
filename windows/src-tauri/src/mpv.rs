//! libmpv, loaded at runtime (libmpv-2.dll, libmpv.2.dylib, libmpv.so.2). mpv draws into a child window (an NSView
//! on macOS, see `host_macos`; a GtkGLArea on Linux, see `host_linux`) kept under the transparent webview, so the UI can sit on top of the video.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;

use libloading::Library;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
#[cfg(target_os = "linux")]
pub use crate::host_linux::*;
#[cfg(target_os = "macos")]
pub use crate::host_macos::*;
#[cfg(windows)]
use windows_sys::Win32::Foundation::RECT;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, GetParent, HWND_BOTTOM, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SetParent, SetWindowPos, ShowWindow, WS_CHILD, WS_EX_NOPARENTNOTIFY, WS_VISIBLE,
};

type Handle = *mut c_void;

#[repr(C)]
struct Event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct EventEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct EventLogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
}

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_INT64: c_int = 4;
const FORMAT_DOUBLE: c_int = 5;

/// The video track, followed for the renderer (see `host_linux`), not the UI.
#[cfg(target_os = "linux")]
const VID: u64 = u64::MAX;

/// The file's first time stamp, which `time-pos` counts from: with the relay's clock, the picture's wall-clock time.
const START_TIME: u64 = u64::MAX - 1;

/// Properties the UI follows, with the format mpv reports them in.
const OBSERVED: &[(&str, c_int)] = &[
    ("pause", FORMAT_FLAG),
    ("paused-for-cache", FORMAT_FLAG),
    ("time-pos", FORMAT_DOUBLE),
    ("duration", FORMAT_DOUBLE),
    ("width", FORMAT_INT64),
    ("height", FORMAT_INT64),
    // End of what the cache holds: on live TV, how far the picture can catch up after a pause.
    ("demuxer-cache-time", FORMAT_DOUBLE),
    // Node properties read as a string come back as JSON.
    ("track-list", FORMAT_STRING),
    // Only its oldest seekable second goes on, as `cache-start`: the start of the buffer bar.
    ("demuxer-cache-state", FORMAT_STRING),
];

/// `mpv_stream_cb_info`.
#[repr(C)]
struct StreamCbInfo {
    cookie: *mut c_void,
    read: Option<extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek: Option<extern "C" fn(*mut c_void, i64) -> i64>,
    size: Option<extern "C" fn(*mut c_void) -> i64>,
    close: Option<extern "C" fn(*mut c_void)>,
    cancel: Option<extern "C" fn(*mut c_void)>,
}

type StreamCbOpen = extern "C" fn(*mut c_void, *mut c_char, *mut StreamCbInfo) -> c_int;

const ERROR_LOADING_FAILED: c_int = -13;
const ERROR_UNSUPPORTED: i64 = -18;

/// A stream the CDM decodes, opened by mpv at its `nightglass-cdm://` address.
extern "C" fn open_decoded(_: *mut c_void, uri: *mut c_char, info: *mut StreamCbInfo) -> c_int {
    let uri = unsafe { CStr::from_ptr(uri) }.to_string_lossy();
    let Some(stream) = nightglass_core::decoded::open_stream(&uri) else { return ERROR_LOADING_FAILED };
    let seek = stream.seekable().then_some(seek_decoded as extern "C" fn(*mut c_void, i64) -> i64);
    let cookie = Box::into_raw(Box::new(stream)).cast();
    unsafe { info.write(StreamCbInfo { cookie, read: Some(read_decoded), seek, size: None, close: Some(close_decoded), cancel: Some(cancel_decoded) }) };
    0
}

extern "C" fn read_decoded(cookie: *mut c_void, buf: *mut c_char, size: u64) -> i64 {
    let stream = unsafe { &*cookie.cast::<nightglass_core::decoded::Stream>() };
    let buf = unsafe { std::slice::from_raw_parts_mut(buf.cast::<u8>(), size as usize) };
    match stream.read(buf) {
        Ok(n) => n as i64,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::Interrupted {
                log::warn!("decoded stream: {e}");
            }
            -1
        }
    }
}

extern "C" fn seek_decoded(cookie: *mut c_void, offset: i64) -> i64 {
    let stream = unsafe { &*cookie.cast::<nightglass_core::decoded::Stream>() };
    match u64::try_from(offset).map_err(|_| std::io::ErrorKind::InvalidInput.into()).and_then(|o| stream.seek(o)) {
        Ok(()) => offset,
        Err(e) => {
            log::warn!("decoded stream: seek to {offset}: {e}");
            ERROR_UNSUPPORTED
        }
    }
}

extern "C" fn close_decoded(cookie: *mut c_void) {
    drop(unsafe { Box::from_raw(cookie.cast::<nightglass_core::decoded::Stream>()) });
}

extern "C" fn cancel_decoded(cookie: *mut c_void) {
    unsafe { &*cookie.cast::<nightglass_core::decoded::Stream>() }.cancel();
}

/// `options` for loading `url`, with the smaller cache a stream of decoded pictures wants: a second of them weighs
/// what minutes of compressed video do.
pub fn with_decoded_options(url: &str, options: &str, tile: bool) -> String {
    if !url.starts_with(&format!("{}://", nightglass_core::decoded::SCHEME)) {
        return options.to_string();
    }
    let cache = if tile { "demuxer-max-bytes=48MiB,demuxer-max-back-bytes=0" } else { "demuxer-max-bytes=96MiB,demuxer-max-back-bytes=96MiB" };
    if options.is_empty() { cache.to_string() } else { format!("{options},{cache}") }
}

/// The `loadfile` that opens again a decoded stream loaded by `loaded`, from where it is: without its `start`.
fn reload_decoded(loaded: &[String]) -> Option<Vec<String>> {
    let url = loaded.get(1).filter(|_| loaded.first().is_some_and(|c| c == "loadfile"))?;
    if !url.starts_with(&format!("{}://", nightglass_core::decoded::SCHEME)) {
        return None;
    }
    let options = |arg: &String| arg.split(',').filter(|o| !o.starts_with("start=")).collect::<Vec<_>>().join(",");
    Some(loaded.iter().enumerate().map(|(i, arg)| if i > 2 && arg.contains('=') { options(arg) } else { arg.clone() }).collect())
}

struct Api {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    observe_property: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    request_log_messages: unsafe extern "C" fn(Handle, *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut Event,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    terminate_destroy: unsafe extern "C" fn(Handle),
    stream_cb_add_ro: Option<unsafe extern "C" fn(Handle, *const c_char, *mut c_void, StreamCbOpen) -> c_int>,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    render: Option<RenderFns>,
    _lib: Library,
}

fn symbol<T: Copy>(lib: &Library, name: &str) -> Result<T, String> {
    let bytes = format!("{name}\0");
    unsafe { lib.get::<T>(bytes.as_bytes()).map(|s| *s).map_err(|e| format!("{name}: {e}")) }
}

impl Api {
    fn load(dll: &Path) -> Result<Self, String> {
        let lib = unsafe { Library::new(dll) }.map_err(|e| format!("{}: {e}", dll.display()))?;
        Ok(Api {
            create: symbol(&lib, "mpv_create")?,
            initialize: symbol(&lib, "mpv_initialize")?,
            set_option_string: symbol(&lib, "mpv_set_option_string")?,
            set_property_string: symbol(&lib, "mpv_set_property_string")?,
            get_property: symbol(&lib, "mpv_get_property")?,
            command: symbol(&lib, "mpv_command")?,
            observe_property: symbol(&lib, "mpv_observe_property")?,
            request_log_messages: symbol(&lib, "mpv_request_log_messages")?,
            wait_event: symbol(&lib, "mpv_wait_event")?,
            error_string: symbol(&lib, "mpv_error_string")?,
            terminate_destroy: symbol(&lib, "mpv_terminate_destroy")?,
            stream_cb_add_ro: symbol(&lib, "mpv_stream_cb_add_ro").ok(),
            #[cfg(target_os = "macos")]
            render: Some(RenderFns {
                create: symbol(&lib, "mpv_render_context_create")?,
                render: symbol(&lib, "mpv_render_context_render")?,
                update: symbol(&lib, "mpv_render_context_update")?,
                free: symbol(&lib, "mpv_render_context_free")?,
            }),
            #[cfg(target_os = "linux")]
            render: Some(RenderFns {
                create: symbol(&lib, "mpv_render_context_create")?,
                render: symbol(&lib, "mpv_render_context_render")?,
                update: symbol(&lib, "mpv_render_context_update")?,
                free: symbol(&lib, "mpv_render_context_free")?,
                command_async: symbol(&lib, "mpv_command_async")?,
            }),
            _lib: lib,
        })
    }
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

/// An mpv instance: the main player lives until the process exits, multi-view tiles come and go.
pub struct Mpv {
    api: Api,
    handle: Handle,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    renderer: Option<std::sync::Arc<Renderer>>,
    /// The last `loadfile` mpv took.
    loaded: std::sync::Mutex<Vec<String>>,
    /// The broadcaster's clock of the file, when the relay serves it.
    clock: std::sync::Mutex<Option<nightglass_core::StreamClock>>,
    start_time: std::sync::Mutex<Option<f64>>,
}

// The libmpv client API is thread-safe.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    pub fn new(dll: &Path, wid: isize) -> Result<Self, String> {
        #[cfg_attr(windows, allow(unused_mut))]
        let mut api = Api::load(dll)?;
        #[cfg(target_os = "linux")]
        numeric_locale();
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create failed".into());
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let render = api.render.take();
        #[cfg_attr(windows, allow(unused_mut))]
        let mut mpv = Mpv {
            api,
            handle,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            renderer: None,
            loaded: Default::default(),
            clock: Default::default(),
            start_time: Default::default(),
        };
        let wid = wid.to_string();
        // macOS and Linux: no `wid` there; the render API draws into the host view's layer, or the host area.
        let (wid_option, vo) = if cfg!(any(target_os = "macos", target_os = "linux")) { ("vo", "libmpv") } else { ("wid", wid.as_str()) };
        let options = [
            (wid_option, vo),
            // Ignore the user's own mpv.conf and scripts: the app owns every setting.
            ("config", "no"),
            ("load-scripts", "no"),
            ("osc", "no"),
            ("ytdl", "no"),
            ("terminal", "no"),
            ("osd-level", "0"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("input-cursor", "no"),
            ("cursor-autohide", "no"),
            // Keep the video window alive between streams, so it never pops above the webview.
            ("force-window", "yes"),
            ("idle", "yes"),
            #[cfg(windows)]
            ("vo", "gpu-next"),
            ("hwdec", "auto-safe"),
            ("background-color", "#000000"),
            ("network-timeout", "20"),
            // A back buffer for live TV: pause, rewind and catch up within it.
            ("cache", "yes"),
            ("demuxer-max-bytes", "150MiB"),
            ("demuxer-max-back-bytes", "300MiB"),
        ];
        for (name, value) in options {
            if let Err(e) = mpv.check(unsafe { (mpv.api.set_option_string)(handle, c(name).as_ptr(), c(value).as_ptr()) }) {
                log::warn!("mpv option {name}={value}: {e}");
            }
        }
        mpv.check(unsafe { (mpv.api.initialize)(handle) })?;
        match mpv.api.stream_cb_add_ro {
            Some(add) => {
                let scheme = c(nightglass_core::decoded::SCHEME);
                if let Err(e) = mpv.check(unsafe { add(handle, scheme.as_ptr(), std::ptr::null_mut(), open_decoded) }) {
                    log::warn!("mpv: {}:// streams: {e}", nightglass_core::decoded::SCHEME);
                }
            }
            None => log::warn!("mpv: no stream callbacks, so no video Widevine decodes itself"),
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(fns) = render {
            mpv.renderer = Some(attach(wid.parse().unwrap_or(0), handle, fns)?);
        }
        unsafe { (mpv.api.request_log_messages)(handle, c("warn").as_ptr()) };
        for (i, (name, format)) in OBSERVED.iter().enumerate() {
            unsafe { (mpv.api.observe_property)(handle, i as u64, c(name).as_ptr(), *format) };
        }
        #[cfg(target_os = "linux")]
        unsafe {
            (mpv.api.observe_property)(handle, VID, c("vid").as_ptr(), FORMAT_STRING)
        };
        unsafe { (mpv.api.observe_property)(handle, START_TIME, c("demuxer-start-time").as_ptr(), FORMAT_DOUBLE) };
        Ok(mpv)
    }

    /// A successful stop command alone does not mean the demuxer has shut down.
    pub fn stop_for_move(&self) -> Result<(), String> {
        self.stop_within(120)?;
        // mpv keeps pause across files. Clear it only after the old stream has
        // stopped so a later handoff back to this device starts playing.
        self.set("pause", "no")
    }

    /// Stops and waits for the stream's connection to be closed, `tries` times 50 ms at most.
    pub fn stop_within(&self, tries: usize) -> Result<(), String> {
        self.loaded.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.command(&["stop"])?;
        for _ in 0..tries {
            let mut idle: c_int = 0;
            self.check(unsafe { (self.api.get_property)(self.handle, c("idle-active").as_ptr(), FORMAT_FLAG, (&raw mut idle).cast()) })?;
            if idle != 0 {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("Player did not stop".into())
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        if !matches!(args.first(), Some(&"stop" | &"quit" | &"change-list")) {
            crate::access::require_playback()?;
        }
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).chain([std::ptr::null()]).collect();
        self.check(unsafe { (self.api.command)(self.handle, ptrs.as_mut_ptr()) })?;
        if args.first() == Some(&"loadfile") {
            *self.loaded.lock().unwrap_or_else(|e| e.into_inner()) = args.iter().map(|a| a.to_string()).collect();
        }
        Ok(())
    }

    /// Whether the decoded stream that just ended goes on in a stream of its own, now loaded.
    fn reloaded(&self) -> bool {
        let loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(args) = reload_decoded(&loaded).filter(|_| nightglass_core::decoded::continues(&loaded[1])) else { return false };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.command(&args) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("mpv: reloading a decoded stream: {e}");
                false
            }
        }
    }

    /// The broadcaster's clock of the next file.
    pub fn set_clock(&self, clock: Option<nightglass_core::StreamClock>) {
        *self.clock.lock().unwrap_or_else(|e| e.into_inner()) = clock;
    }

    fn clock(&self) -> Option<(nightglass_core::StreamClock, f64)> {
        let start_time = (*self.start_time.lock().unwrap_or_else(|e| e.into_inner()))?;
        Some((self.clock.lock().unwrap_or_else(|e| e.into_inner()).clone()?, start_time))
    }

    /// When the broadcaster showed the picture at `time_pos`, in milliseconds since the epoch.
    fn absolute(&self, time_pos: f64) -> Option<i64> {
        let (clock, start_time) = self.clock()?;
        clock.wall_ms(start_time + time_pos)
    }

    /// To the picture the broadcaster showed at `ms`.
    pub fn seek_absolute(&self, ms: i64) -> Result<(), String> {
        let (clock, start_time) = self.clock().ok_or("No absolute position in this stream.")?;
        let pts = clock.pts(ms).ok_or("No absolute position in this stream.")?;
        self.command(&["seek", &format!("{:.3}", pts - start_time), "absolute+exact"])
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        self.set("speed", &speed.to_string())
    }

    /// The headers of the next file. mpv has its own options for the user agent and the referrer.
    pub fn headers(&self, headers: &std::collections::HashMap<String, String>) -> Result<(), String> {
        let own = |name: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str());
        self.set("user-agent", own("User-Agent").unwrap_or(nightglass_core::USER_AGENT))?;
        self.set("referrer", own("Referer").unwrap_or(""))?;
        self.command(&["change-list", "http-header-fields", "clr", ""])?;
        for (name, value) in headers.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("User-Agent") && !k.eq_ignore_ascii_case("Referer")) {
            // `append` adds one item as is: a value may hold commas.
            self.command(&["change-list", "http-header-fields", "append", &format!("{name}: {value}")])?;
        }
        Ok(())
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.check(unsafe { (self.api.set_property_string)(self.handle, c(name).as_ptr(), c(value).as_ptr()) })
    }

    fn check(&self, code: c_int) -> Result<(), String> {
        if code >= 0 {
            return Ok(());
        }
        Err(unsafe { CStr::from_ptr((self.api.error_string)(code)) }.to_string_lossy().into_owned())
    }

    fn address(&self, app: &AppHandle) -> Option<url::Url> {
        app.try_state::<nightglass_core::RelayServer>()?.origin(self.loaded.lock().unwrap_or_else(|e| e.into_inner()).get(1)?)
    }

    /// Forwards mpv events to the webview as `event_name` events, until mpv shuts down. A tile's carry its index.
    pub fn pump(&self, app: &AppHandle, event_name: &str, tile: Option<usize>) {
        let mut last_time = f64::NEG_INFINITY;
        let mut last_cache = f64::NEG_INFINITY;
        let mut last_start = f64::NEG_INFINITY;
        // Why the server turned the file down, which `end-file` leaves out. Only until it opens: a stream goes on after a lost segment.
        let (mut opened, mut refused) = (false, None);
        loop {
            let event = unsafe { &*(self.api.wait_event)(self.handle, -1.0) };
            let payload = match event.event_id {
                1 => break,
                2 => {
                    let m = unsafe { &*(event.data as *const EventLogMessage) };
                    let text = unsafe { CStr::from_ptr(m.text) }.to_string_lossy();
                    let prefix = unsafe { CStr::from_ptr(m.prefix) }.to_string_lossy();
                    log::warn!("mpv [{prefix}] {}", text.trim_end());
                    refused = http_status(&text).filter(|_| !opened).or(refused);
                    continue;
                }
                6 => {
                    (opened, refused) = (false, None);
                    continue;
                }
                7 => {
                    let end = unsafe { &*(event.data as *const EventEndFile) };
                    if matches!(end.reason, 0 | 4) && self.reloaded() {
                        continue;
                    }
                    let reason = match end.reason {
                        0 => "eof",
                        2 => "stop",
                        3 => "quit",
                        4 => "error",
                        _ => "other",
                    };
                    let view = tile.map_or_else(|| nightglass_sync::MAIN.to_owned(), nightglass_sync::tile);
                    let over = self.address(app).zip(app.try_state::<nightglass_core::Http>()).filter(|_| matches!(end.reason, 0 | 4));
                    if let Some((url, http)) = &over {
                        http.ended(&view, |told| told == url);
                    }
                    let mut error = (end.reason == 4).then(|| unsafe { CStr::from_ptr((self.api.error_string)(end.error)) }.to_string_lossy().into_owned());
                    if let (Some(error), Some(status)) = (&mut error, refused.take()) {
                        error.push_str(&format!(" (HTTP {status})"));
                        if let Some((url, http)) = &over {
                            http.video_refused(url, status);
                        }
                    }
                    json!({ "event": "end-file", "reason": reason, "error": error })
                }
                8 => {
                    opened = true;
                    if let Some((url, http)) = self.address(app).zip(app.try_state::<nightglass_core::Http>()) {
                        http.video_opened(&url);
                    }
                    json!({ "event": "file-loaded" })
                }
                21 => json!({ "event": "playback-restart" }),
                #[cfg(target_os = "linux")]
                22 if event.reply_userdata == VID => {
                    if let Some(renderer) = &self.renderer {
                        renderer.track_changed(match property(event).1 {
                            Value::Null => None,
                            Value::String(track) => Some(track),
                            track => Some(track.to_string()),
                        });
                    }
                    continue;
                }
                22 if event.reply_userdata == START_TIME => {
                    *self.start_time.lock().unwrap_or_else(|e| e.into_inner()) = property(event).1.as_f64();
                    continue;
                }
                22 => {
                    let (name, value) = property(event);
                    let mut absolute = None;
                    // time-pos changes every frame; a few updates a second are enough for a clock.
                    if name == "time-pos" {
                        let t = value.as_f64().unwrap_or(0.0);
                        if (t - last_time).abs() < 0.25 {
                            continue;
                        }
                        last_time = t;
                        absolute = value.as_f64().and_then(|t| self.absolute(t));
                    }
                    if name == "demuxer-cache-time" {
                        let t = value.as_f64().unwrap_or(0.0);
                        if (t - last_cache).abs() < 1.0 {
                            continue;
                        }
                        last_cache = t;
                    }
                    if name == "demuxer-cache-state" {
                        let Some(start) = cache_start(&value) else { continue };
                        if (start - last_start).abs() < 1.0 {
                            continue;
                        }
                        last_start = start;
                        json!({ "event": "property", "name": "cache-start", "value": start })
                    } else if let Some(absolute) = absolute {
                        json!({ "event": "property", "name": name, "value": value, "absolute": absolute })
                    } else {
                        json!({ "event": "property", "name": name, "value": value })
                    }
                }
                _ => continue,
            };
            let payload = match (tile, payload) {
                (Some(i), Value::Object(mut o)) => {
                    o.insert("tile".into(), json!(i));
                    Value::Object(o)
                }
                (_, p) => p,
            };
            if let Err(e) = app.emit(event_name, payload) {
                log::warn!("mpv event: {e}");
            }
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(renderer) = &self.renderer {
            renderer.free();
        }
        unsafe { (self.api.terminate_destroy)(self.handle) };
    }
}

fn property(event: &Event) -> (String, Value) {
    let p = unsafe { &*(event.data as *const EventProperty) };
    let name = unsafe { CStr::from_ptr(p.name) }.to_string_lossy().into_owned();
    // Format NONE means the property is unavailable (no file, no video…).
    let value = unsafe {
        match p.format {
            FORMAT_FLAG => json!(*(p.data as *const c_int) != 0),
            FORMAT_INT64 => json!(*(p.data as *const i64)),
            FORMAT_DOUBLE => json!(*(p.data as *const f64)),
            FORMAT_STRING => {
                let s = CStr::from_ptr(*(p.data as *const *const c_char)).to_string_lossy();
                serde_json::from_str(&s).unwrap_or_else(|_| json!(s))
            }
            _ => Value::Null,
        }
    };
    (name, value)
}

/// Where the seekable range that reaches furthest (the live edge, after a seek outside the cache) starts.
fn cache_start(state: &Value) -> Option<f64> {
    state["seekable-ranges"]
        .as_array()?
        .iter()
        .filter_map(|r| Some((r["start"].as_f64()?, r["end"].as_f64()?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(start, _)| start)
}

/// A bare child window at the bottom of the main window's z-order, for mpv to draw into.
#[cfg(windows)]
pub fn video_host(parent: isize) -> isize {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(parent as _, &mut r);
        let hwnd = CreateWindowExW(
            WS_EX_NOPARENTNOTIFY,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            r.right,
            r.bottom,
            parent as _,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        hwnd as isize
    }
}

/// A child window for a multi-view tile, at `rect` (x, y, width, height in physical pixels).
#[cfg(windows)]
pub fn tile_host(parent: isize, rect: [i32; 4]) -> isize {
    let host = video_host(parent);
    move_host(host, rect);
    host
}

#[cfg(windows)]
pub fn move_host(host: isize, [x, y, w, h]: [i32; 4]) {
    unsafe { SetWindowPos(host as _, std::ptr::null_mut(), x, y, w.max(1), h.max(1), SWP_NOZORDER | SWP_NOACTIVATE) };
}

#[cfg(windows)]
pub fn show_host(host: isize, visible: bool) {
    unsafe { ShowWindow(host as _, if visible { SW_SHOWNA } else { SW_HIDE }) };
}

#[cfg(windows)]
pub fn destroy_host(host: isize) {
    unsafe { DestroyWindow(host as _) };
}

/// Moves the video window into `parent` (the main window, or the PiP one), filling it, under its webview.
#[cfg(windows)]
pub fn adopt_host(host: isize, parent: isize) {
    unsafe {
        SetParent(host as _, parent as _);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(parent as _, &mut r);
        SetWindowPos(host as _, HWND_BOTTOM, 0, 0, r.right, r.bottom, SWP_NOACTIVATE);
    }
}

/// The window the video window is in now.
#[cfg(windows)]
pub fn host_parent(host: isize) -> isize {
    unsafe { GetParent(host as _) as isize }
}

/// Keeps the video window the size of its window's client area.
#[cfg(windows)]
pub fn resize_host(host: isize, width: u32, height: u32) {
    unsafe {
        SetWindowPos(host as _, std::ptr::null_mut(), 0, 0, width as i32, height as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// The status in what the player says of a request the server turned down: `HTTP error 403 Forbidden`.
fn http_status(text: &str) -> Option<u16> {
    let status = text.split_once("HTTP error ")?.1.get(..3)?.parse().ok()?;
    (400..600).contains(&status).then_some(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_streams_reload_from_where_they_are() {
        let loaded = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(reload_decoded(&loaded(&["loadfile", "https://s.test/a.m3u8", "replace"])), None);
        assert_eq!(
            reload_decoded(&loaded(&["loadfile", "nightglass-cdm://t", "replace", "-1", "start=30,demuxer-max-bytes=96MiB"])),
            Some(loaded(&["loadfile", "nightglass-cdm://t", "replace", "-1", "demuxer-max-bytes=96MiB"]))
        );
        assert_eq!(reload_decoded(&loaded(&["loadfile", "nightglass-cdm://t", "replace"])), Some(loaded(&["loadfile", "nightglass-cdm://t", "replace"])));
    }

    #[test]
    fn decoded_streams_load_with_a_smaller_cache() {
        assert_eq!(with_decoded_options("https://s.test/a.m3u8", "start=3", false), "start=3");
        assert_eq!(with_decoded_options("nightglass-cdm://t", "", true), "demuxer-max-bytes=48MiB,demuxer-max-back-bytes=0");
        assert_eq!(with_decoded_options("nightglass-cdm://t", "sid=no", false), "sid=no,demuxer-max-bytes=96MiB,demuxer-max-back-bytes=96MiB");
    }

    #[test]
    fn cache_start_is_that_of_the_range_reaching_furthest() {
        let state = json!({ "seekable-ranges": [{ "start": 5.0, "end": 40.0 }, { "start": 90.0, "end": 120.0 }] });
        assert_eq!(cache_start(&state), Some(90.0));
        assert_eq!(cache_start(&json!({ "seekable-ranges": [] })), None);
        assert_eq!(cache_start(&json!(null)), None);
    }

    #[test]
    fn reads_the_status_a_server_refused_with() {
        assert_eq!(http_status("https: HTTP error 403 Forbidden\n"), Some(403));
        assert_eq!(http_status("http: HTTP error 458 "), Some(458));
        for other in ["Failed to open http://panel.test/live/403/1.ts.", "HTTP error 4", "HTTP error none", ""] {
            assert_eq!(http_status(other), None, "{other}");
        }
    }
}
