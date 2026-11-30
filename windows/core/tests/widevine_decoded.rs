//! Real Widevine streams through Google's CDM and its decoder: Axinom's public DASH test vector (1080p H.264, one key)
//! and its CMAF one as HLS (`cbcs`, byte ranges), their licences from Axinom's test server with the tokens Axinom
//! publishes for them, and Shaka's Angel One HLS (`cenc`, pssh in the init segments) with the licence from Shaka's
//! demo proxy. Google's desktop CDM releases their video only decoded, so the relay must hand over a
//! `nightglass-cdm://` stream: pictures and sound in Matroska.
//! Set `NIGHTGLASS_WIDEVINE_CDM` to a `libwidevinecdm` file and `NIGHTGLASS_NETWORK_TESTS` to run them.
//! `NIGHTGLASS_MPV` names a libmpv to play a decoded stream with and seek in it, `NIGHTGLASS_MPV_VO` its `vo` (null).
//! `NIGHTGLASS_DECODED_FIFO` names a FIFO the stream is copied into as it is read, for a player to show it;
//! `NIGHTGLASS_DECODED_SECONDS` how long to read (12 s), `NIGHTGLASS_DECODED_SHOWN` the height shown (720, 0 for the full player).

use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nightglass_core::{BoxFuture, Catalog, Config, Http, KeySystem, LicenseRequest, Manifest, Playback, Provider, ProviderInfo, RelayServer, Request, Result, decoded};
use nightglass_drm::client::{Backend, Helper};
use url::Url;

const MANIFEST: &str = "https://media.axprod.net/TestVectors/Dash/protected_dash_1080p_h264_singlekey/manifest.mpd";
const CMAF: &str = "https://media.axprod.net/TestVectors/Cmaf/protected_1080p_h264_cbcs/manifest.m3u8";
const ANGEL_ONE: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine-hls/hls.m3u8";
const LICENSE: &str = "https://drm-widevine-licensing.axprod.net/AcquireLicense";
const SHAKA_LICENSE: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";
/// Published by Axinom with the CMAF test vector (github.com/Axinom/public-test-vectors).
const CMAF_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJ2ZXJzaW9uIjogMSwKImNvbV9rZXlfaWQiOiAiZjM0ZjgzZWMtZTQyNS00OTYzLWExODMtYjRkNDAwYmNlNDQ0IiwKIm1lc3NhZ2UiOiB7CiAgInR5cGUiOiAiZW50aXRsZW1lbnRfbWVzc2FnZSIsCiAgInZlcnNpb24iOiAyLAogICJsaWNlbnNlIjogewogICAgImFsbG93X3BlcnNpc3RlbmNlIjogdHJ1ZQogIH0sCiAgImNvbnRlbnRfa2V5c19zb3VyY2UiOiB7CiAgICAiaW5saW5lIjogWwogICAgICB7CiAgICAgICAgImlkIjogIjMwMmY4MGRkLTQxMWUtNDg4Ni1iY2E1LWJiMWY4MDE4YTAyNCIsCiAgICAgICAgImVuY3J5cHRlZF9rZXkiOiAiMWVYeWhGWmNGVjljemNtZG5BREpMdz09IiwKICAgICAgICAiaXYiOiAiZC8wWWlhcjBGRHNJVlVpendQbGJtZz09IiwKICAgICAgICAidXNhZ2VfcG9saWN5IjogIlBvbGljeSBBIgogICAgICB9CiAgICBdCiAgfSwKICAiY29udGVudF9rZXlfdXNhZ2VfcG9saWNpZXMiOiBbCiAgICB7CiAgICAgICJuYW1lIjogIlBvbGljeSBBIiwKICAgICAgInBsYXlyZWFkeSI6IHsKICAgICAgICAibWluX2RldmljZV9zZWN1cml0eV9sZXZlbCI6IDE1MCwKICAgICAgICAicGxheV9lbmFibGVycyI6IFsKICAgICAgICAgICI3ODY2MjdEOC1DMkE2LTQ0QkUtOEY4OC0wOEFFMjU1QjAxQTciCiAgICAgICAgXQogICAgICB9CiAgICB9CiAgXQp9fQ.5VxBJQsgGVissi9WCNpT7IoykEAmxaEcif6F3SeLvzU";
/// Published by Axinom with the DASH test vector (github.com/Axinom/public-test-vectors).
const TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJ2ZXJzaW9uIjogMSwKImNvbV9rZXlfaWQiOiAiZjM0ZjgzZWMtZTQyNS00OTYzLWExODMtYjRkNDAwYmNlNDQ0IiwKIm1lc3NhZ2UiOiB7CiAgInR5cGUiOiAiZW50aXRsZW1lbnRfbWVzc2FnZSIsCiAgInZlcnNpb24iOiAyLAogICJsaWNlbnNlIjogewogICAgImFsbG93X3BlcnNpc3RlbmNlIjogdHJ1ZQogIH0sCiAgImNvbnRlbnRfa2V5c19zb3VyY2UiOiB7CiAgICAiaW5saW5lIjogWwogICAgICB7CiAgICAgICAgImlkIjogIjQwNjBhODY1LTg4NzgtNDI2Ny05Y2JmLTkxYWU1YmFlMWU3MiIsCiAgICAgICAgImVuY3J5cHRlZF9rZXkiOiAieE5LNVNvRzRseGdHbGpRY2ZMOVRXQT09IiwKICAgICAgICAiaXYiOiAiTkJOYUpPcGI3MnNTYzBkSXFJejJQdz09IiwKICAgICAgICAidXNhZ2VfcG9saWN5IjogIlBvbGljeSBBIgogICAgICB9CiAgICBdCiAgfSwKICAiY29udGVudF9rZXlfdXNhZ2VfcG9saWNpZXMiOiBbCiAgICB7CiAgICAgICJuYW1lIjogIlBvbGljeSBBIiwKICAgICAgInBsYXlyZWFkeSI6IHsKICAgICAgICAibWluX2RldmljZV9zZWN1cml0eV9sZXZlbCI6IDE1MCwKICAgICAgICAicGxheV9lbmFibGVycyI6IFsKICAgICAgICAgICI3ODY2MjdEOC1DMkE2LTQ0QkUtOEY4OC0wOEFFMjU1QjAxQTciCiAgICAgICAgXQogICAgICB9CiAgICB9CiAgXQp9fQ.3Ti5rkzgw77GOXIpZWqNBUX16DXvph_NiJPCejrDStA";

/// A test licence server, and the header its token goes in.
struct Axinom {
    info: ProviderInfo,
    http: Http,
    license: &'static str,
    token: Option<&'static str>,
}

impl Provider for Axinom {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn catalog<'a>(&'a self, _config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async { Ok(Catalog::default()) })
    }

    fn license<'a>(&'a self, _config: &'a Config, request: &'a LicenseRequest) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            let mut headers = vec![("Content-Type".into(), "application/octet-stream".into())];
            headers.extend(self.token.map(|t| ("X-AxDRM-Message".into(), t.into())));
            let request = Request { method: "POST".into(), url: Url::parse(self.license).unwrap(), headers, body: Some(request.challenge.clone()), browser: None };
            let answer = self.http.send(request).await?;
            assert_eq!(answer.status, 200, "{}", String::from_utf8_lossy(&answer.body));
            Ok(answer.body)
        })
    }
}

fn helper() -> std::path::PathBuf {
    std::env::var_os("NIGHTGLASS_CDM_HELPER").map_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/debug/nightglass-cdm"), Into::into)
}

/// One cluster of the stream: its track and timestamp, and its frame.
fn next_block(stream: &mut impl FnMut(usize) -> Vec<u8>) -> (u8, u64, Vec<u8>) {
    let vint = |stream: &mut dyn FnMut(usize) -> Vec<u8>, keep_marker: bool| {
        let first = stream(1)[0];
        let length = first.leading_zeros() as usize + 1;
        let mut value = u64::from(if keep_marker { first } else { first & 0xffu8.checked_shr(length as u32).unwrap_or(0) });
        for byte in stream(length - 1) {
            value = (value << 8) | u64::from(byte);
        }
        value
    };
    loop {
        let id = vint(stream, true);
        let size = vint(stream, false) as usize;
        if id == 0x18538067 {
            continue;
        }
        if id != 0x1F43B675 {
            stream(size);
            continue;
        }
        let body = stream(size);
        let (mut at, mut timestamp) = (0, 0);
        while at < body.len() {
            let mut cursor = |n: usize| {
                let part = body[at..at + n].to_vec();
                at += n;
                part
            };
            let id = vint(&mut cursor, true);
            let size = vint(&mut cursor, false) as usize;
            let value = cursor(size);
            match id {
                0xE7 => timestamp = value.iter().fold(0u64, |v, b| (v << 8) | u64::from(*b)),
                0xA3 => return (value[0] & 0x7f, timestamp, value[4..].to_vec()),
                _ => {}
            }
        }
    }
}

/// What a decoded stream gave: pictures, sound frames, the last picture's timestamp, each picture's mean luma.
struct Played {
    first: Option<u64>,
    pictures: u64,
    sound: u64,
    last: Option<u64>,
    lumas: Vec<u64>,
}

/// `manifest` opened through Google's CDM, its licence from `license`: the `nightglass-cdm://` address of its decoded
/// stream; none when the CDM or the network is not to be used.
async fn open(manifest: &str, license: &'static str, token: Option<&'static str>) -> Option<String> {
    let (Some(cdm), Some(_)) = (std::env::var_os("NIGHTGLASS_WIDEVINE_CDM"), std::env::var_os("NIGHTGLASS_NETWORK_TESTS")) else {
        eprintln!("NIGHTGLASS_WIDEVINE_CDM or NIGHTGLASS_NETWORK_TESTS unset: skipped");
        return None;
    };
    assert!(helper().exists(), "build nightglass-cdm first, or set NIGHTGLASS_CDM_HELPER");
    let http = Http::new();
    let info = ProviderInfo { id: "test".into(), name: "Test".into(), fields: Vec::new(), resolves_streams: true, presets: Vec::new() };
    let provider = Arc::new(Axinom { info, http: http.clone(), license, token });
    let mut playback = Playback::from(Url::parse(manifest).unwrap());
    let kind = if manifest.ends_with(".m3u8") { Manifest::Hls } else { Manifest::Dash };
    playback.drm = Some(nightglass_core::Drm { key_system: KeySystem::Widevine, manifest: kind, certificate: None, pssh: None, context: String::new() });
    let relay = RelayServer::new(http);
    let shown = std::env::var("NIGHTGLASS_DECODED_SHOWN").ok().and_then(|s| s.parse().ok()).unwrap_or(720);
    let helper = Helper::start(&Backend::native(helper(), cdm)).await.unwrap();
    helper.initialize().await.unwrap();
    let opened = relay.open_protected_shown(provider, Config::new(), playback, Arc::new(helper), (shown > 0).then_some(shown)).await.unwrap();
    assert_eq!(opened.url.scheme(), decoded::SCHEME, "{}", opened.url);
    Some(opened.url.to_string())
}

/// `manifest` decoded and read for `NIGHTGLASS_DECODED_SECONDS`.
async fn play(manifest: &str, license: &'static str, token: Option<&'static str>) -> Option<Played> {
    let started = Instant::now();
    let address = open(manifest, license, token).await?;
    let read = tokio::task::spawn_blocking(move || {
        let stream = decoded::open_stream(&address).expect("the stream, once");
        let mut fifo = std::env::var_os("NIGHTGLASS_DECODED_FIFO").map(|p| std::fs::OpenOptions::new().write(true).open(p).unwrap());
        let mut take = |n: usize| {
            let mut out = vec![0; n];
            let mut at = 0;
            while at < n {
                let got = stream.read(&mut out[at..]).unwrap();
                assert!(got > 0, "the stream ended");
                at += got;
            }
            if let Some(fifo) = fifo.as_mut() {
                fifo.write_all(&out).unwrap();
            }
            out
        };
        assert_eq!(take(4), [0x1A, 0x45, 0xDF, 0xA3]);
        let size = take(1)[0];
        assert_eq!(size & 0x80, 0x80, "a one-byte EBML header size");
        take(usize::from(size & 0x7f));
        let seconds: u64 = std::env::var("NIGHTGLASS_DECODED_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let mut played = Played { first: None, pictures: 0, sound: 0, last: None, lumas: Vec::new() };
        while played.last.is_none_or(|l| l < seconds * 1_000_000) {
            let (track, timestamp, frame) = next_block(&mut take);
            if track == 1 {
                played.pictures += 1;
                assert!(played.last.is_none_or(|l| timestamp > l), "pictures in order: {timestamp} after {:?}", played.last);
                played.last = Some(timestamp);
                played.first.get_or_insert(timestamp);
                played.lumas.push(frame[..frame.len() * 2 / 3].iter().map(|&y| u64::from(y)).sum::<u64>() / (frame.len() as u64 * 2 / 3));
            } else {
                played.sound += 1;
            }
        }
        played
    });
    let played = tokio::time::timeout(Duration::from_secs(300), read).await.unwrap().unwrap();
    eprintln!("{} pictures from {:?} and {} sound frames up to {:?} µs in {:?}; mean luma every second {:?}", played.pictures, played.first, played.sound, played.last, started.elapsed(), played.lumas.iter().step_by(24).collect::<Vec<_>>());
    assert!(played.sound > 0, "sound came along");
    assert!(played.first.is_some_and(|f| f < 500_000), "from the first picture on");
    assert!(played.lumas.windows(2).any(|w| w[0] != w[1]), "the picture moves");
    Some(played)
}

#[tokio::test(flavor = "multi_thread")]
async fn axinom_video_plays_through_google_s_decoder() {
    play(MANIFEST, LICENSE, Some(TOKEN)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn axinom_cmaf_hls_cbcs_plays_through_google_s_decoder() {
    play(CMAF, LICENSE, Some(CMAF_TOKEN)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shaka_angel_one_hls_cenc_plays_through_google_s_decoder() {
    play(ANGEL_ONE, SHAKA_LICENSE, None).await;
}

/// The stream's header, read whole: the pipe hands it over in one piece.
fn header(stream: &decoded::Stream) -> Vec<u8> {
    let mut buf = vec![0; 1 << 20];
    let n = stream.read(&mut buf).unwrap();
    buf.truncate(n);
    assert_eq!(buf[..4], [0x1A, 0x45, 0xDF, 0xA3]);
    buf
}

/// The times of a header's cues, in microseconds, read from its `Cues` element.
fn cue_times(header: &[u8]) -> Vec<u64> {
    let start = header.windows(4).position(|w| w == [0x1C, 0x53, 0xBB, 0x6B]).expect("cues") + 4;
    let mut times = Vec::new();
    let mut at = start + header[start].leading_zeros() as usize + 1;
    while let Some(point) = header[at..].windows(2).position(|w| w[0] == 0xB3 && w[1] & 0x80 != 0) {
        at += point + 1;
        let size = usize::from(header[at] & 0x7f);
        times.push(header[at + 1..at + 1 + size].iter().fold(0u64, |v, b| (v << 8) | u64::from(*b)));
        at += 1 + size;
    }
    times
}

/// The first picture from where the stream is: its timestamp and a hash of its luma.
fn first_picture(stream: &decoded::Stream) -> (u64, u64) {
    let mut take = |n: usize| {
        let mut out = vec![0; n];
        let mut at = 0;
        while at < n {
            let got = stream.read(&mut out[at..]).unwrap();
            assert!(got > 0, "the stream ended");
            at += got;
        }
        out
    };
    loop {
        let (track, timestamp, frame) = next_block(&mut take);
        if track == 1 {
            let luma = &frame[..frame.len() * 2 / 3];
            return (timestamp, luma.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3)));
        }
    }
}

/// Forward to the cue nearest 300 s, back to the one nearest 20 s: the first picture after each seek is the one
/// another stream shows at that time when it decodes on from two segments before, bit for bit, and the pictures go
/// on from there.
#[tokio::test(flavor = "multi_thread")]
async fn axinom_seeks_forward_and_back_through_google_s_decoder() {
    let Some(address) = open(MANIFEST, LICENSE, Some(TOKEN)).await else { return };
    let seeking = tokio::task::spawn_blocking(move || {
        let stream = decoded::open_stream(&address).unwrap();
        assert!(stream.seekable());
        let header = header(&stream);
        let cues = cue_times(&header);
        assert!(cues.len() > 150 && cues[1] > cues[0], "a cue for each 4 s segment: {:?}", &cues[..cues.len().min(4)]);
        let nearest = |at: u64| (0..cues.len()).min_by_key(|&k| cues[k].abs_diff(at)).unwrap();
        let mut seen = Vec::new();
        for target in [300_000_000, 20_000_000] {
            let k = nearest(target);
            let started = Instant::now();
            stream.seek(header.len() as u64 + k as u64 * (1 << 40)).unwrap();
            let (timestamp, hash) = first_picture(&stream);
            eprintln!("cue {k} at {} µs: first picture at {timestamp} µs after {:?}", cues[k], started.elapsed());
            assert!(timestamp >= cues[k] && timestamp < cues[k] + 500_000, "from the cue's keyframe on");
            let (next, _) = first_picture(&stream);
            assert!(next > timestamp && next < timestamp + 100_000, "the pictures go on");
            seen.push((timestamp, hash));
        }
        seen
    });
    let seen = tokio::time::timeout(Duration::from_secs(120), seeking).await.unwrap().unwrap();
    let Some(address) = open(MANIFEST, LICENSE, Some(TOKEN)).await else { return };
    let reading = tokio::task::spawn_blocking(move || {
        let stream = decoded::open_stream(&address).unwrap();
        let header = header(&stream);
        let cues = cue_times(&header);
        let mut found = Vec::new();
        for (timestamp, hash) in &seen {
            let k = cues.iter().rposition(|&c| c <= *timestamp).unwrap().saturating_sub(2);
            stream.seek(header.len() as u64 + k as u64 * (1 << 40)).unwrap();
            loop {
                let (at, sequential) = first_picture(&stream);
                if at >= *timestamp {
                    assert_eq!(at, *timestamp);
                    found.push(sequential == *hash);
                    break;
                }
            }
        }
        found
    });
    let found = tokio::time::timeout(Duration::from_secs(300), reading).await.unwrap().unwrap();
    assert_eq!(found, vec![true, true], "the same pictures as when read on from further back");
}

/// libmpv, loaded at run time, as far as playing a decoded stream through stream callbacks and reading its state.
mod mpv {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    use nightglass_core::decoded;

    #[repr(C)]
    struct Info {
        cookie: *mut c_void,
        read: Option<extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
        seek: Option<extern "C" fn(*mut c_void, i64) -> i64>,
        size: Option<extern "C" fn(*mut c_void) -> i64>,
        close: Option<extern "C" fn(*mut c_void)>,
        cancel: Option<extern "C" fn(*mut c_void)>,
    }

    extern "C" fn open(_: *mut c_void, uri: *mut c_char, info: *mut Info) -> c_int {
        let uri = unsafe { CStr::from_ptr(uri) }.to_string_lossy();
        let Some(stream) = decoded::open_stream(&uri) else { return -13 };
        let seek = stream.seekable().then_some(seek as extern "C" fn(*mut c_void, i64) -> i64);
        let cookie = Box::into_raw(Box::new(stream)).cast();
        unsafe { info.write(Info { cookie, read: Some(read), seek, size: None, close: Some(close), cancel: Some(cancel) }) };
        0
    }

    fn stream<'a>(cookie: *mut c_void) -> &'a decoded::Stream {
        unsafe { &*cookie.cast::<decoded::Stream>() }
    }

    extern "C" fn read(cookie: *mut c_void, buf: *mut c_char, size: u64) -> i64 {
        let buf = unsafe { std::slice::from_raw_parts_mut(buf.cast::<u8>(), size as usize) };
        stream(cookie).read(buf).map_or(-1, |n| n as i64)
    }

    extern "C" fn seek(cookie: *mut c_void, offset: i64) -> i64 {
        stream(cookie).seek(offset as u64).map_or(-18, |()| offset)
    }

    extern "C" fn close(cookie: *mut c_void) {
        drop(unsafe { Box::from_raw(cookie.cast::<decoded::Stream>()) });
    }

    extern "C" fn cancel(cookie: *mut c_void) {
        stream(cookie).cancel();
    }

    pub struct Mpv {
        library: libloading::Library,
        handle: *mut c_void,
    }

    unsafe impl Send for Mpv {}

    impl Mpv {
        pub fn new(path: &std::ffi::OsStr, options: &[(&str, &str)]) -> Mpv {
            let library = unsafe { libloading::Library::new(path) }.unwrap();
            let handle = unsafe { library.get::<unsafe extern "C" fn() -> *mut c_void>(b"mpv_create").unwrap()() };
            let mpv = Mpv { library, handle };
            for (name, value) in options {
                let (name, value) = (CString::new(*name).unwrap(), CString::new(*value).unwrap());
                assert_eq!(unsafe { mpv.symbol::<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int>(b"mpv_set_option_string")(mpv.handle, name.as_ptr(), value.as_ptr()) }, 0);
            }
            assert_eq!(unsafe { mpv.symbol::<unsafe extern "C" fn(*mut c_void) -> c_int>(b"mpv_initialize")(mpv.handle) }, 0);
            let scheme = CString::new(decoded::SCHEME).unwrap();
            type Add = unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void, extern "C" fn(*mut c_void, *mut c_char, *mut Info) -> c_int) -> c_int;
            assert_eq!(unsafe { mpv.symbol::<Add>(b"mpv_stream_cb_add_ro")(mpv.handle, scheme.as_ptr(), std::ptr::null_mut(), open) }, 0);
            mpv
        }

        fn symbol<T: Copy>(&self, name: &[u8]) -> T {
            unsafe { *self.library.get::<T>(name).unwrap() }
        }

        pub fn command(&self, command: &str) {
            let command = CString::new(command).unwrap();
            assert_eq!(unsafe { self.symbol::<unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int>(b"mpv_command_string")(self.handle, command.as_ptr()) }, 0, "{command:?}");
        }

        pub fn get(&self, name: &str) -> Option<String> {
            let name = CString::new(name).unwrap();
            let value = unsafe { self.symbol::<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char>(b"mpv_get_property_string")(self.handle, name.as_ptr()) };
            if value.is_null() {
                return None;
            }
            let text = unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned();
            unsafe { self.symbol::<unsafe extern "C" fn(*mut c_void)>(b"mpv_free")(value.cast()) };
            Some(text)
        }

        pub fn number(&self, name: &str) -> Option<f64> {
            self.get(name).and_then(|v| v.parse().ok())
        }
    }

    impl Drop for Mpv {
        fn drop(&mut self) {
            unsafe { self.symbol::<unsafe extern "C" fn(*mut c_void)>(b"mpv_terminate_destroy")(self.handle) };
        }
    }
}

/// mpv plays the decoded stream and seeks in it, forward then back: after each seek it plays on from the target,
/// sound and pictures in sync, without stalling. `NIGHTGLASS_MPV_SHOTS` names a directory for a screenshot command
/// (`NIGHTGLASS_MPV_SHOOT`, run with the shot's path) after each seek.
#[tokio::test(flavor = "multi_thread")]
async fn axinom_seeks_in_mpv() {
    let Some(library) = std::env::var_os("NIGHTGLASS_MPV") else {
        eprintln!("NIGHTGLASS_MPV unset: skipped");
        return;
    };
    let Some(address) = open(MANIFEST, LICENSE, Some(TOKEN)).await else { return };
    let vo = std::env::var("NIGHTGLASS_MPV_VO").unwrap_or_else(|_| "null".into());
    let playing = tokio::task::spawn_blocking(move || {
        let wait = |seconds: f64| std::thread::sleep(Duration::from_secs_f64(seconds));
        let mpv = mpv::Mpv::new(&library, &[("vo", &vo), ("ao", "null"), ("keep-open", "yes"), ("force-window", "yes"), ("hr-seek", "yes"), ("demuxer-max-bytes", "96MiB"), ("demuxer-max-back-bytes", "96MiB")]);
        mpv.command(&format!("loadfile {address}"));
        let shot = |name: &str| {
            let (Some(dir), Ok(shoot)) = (std::env::var_os("NIGHTGLASS_MPV_SHOTS"), std::env::var("NIGHTGLASS_MPV_SHOOT")) else { return };
            let path = std::path::Path::new(&dir).join(format!("{name}.png"));
            let status = std::process::Command::new("sh").arg("-c").arg(format!("{shoot} '{}'", path.display())).status().unwrap();
            assert!(status.success(), "{shoot}");
        };
        let started = Instant::now();
        while mpv.number("time-pos").is_none_or(|t| t < 2.0) {
            assert!(started.elapsed() < Duration::from_secs(60), "plays");
            wait(0.2);
        }
        let duration = mpv.number("duration").unwrap();
        assert!((duration - 734.0).abs() < 2.0, "{duration}");
        assert_eq!(mpv.get("seekable").as_deref(), Some("yes"));
        assert_eq!(mpv.get("video-params/pixelformat").as_deref(), Some("yuv420p"));
        shot("start");
        let mut report = Vec::new();
        for target in [400.0, 120.0, 610.0, 30.0] {
            let drops = mpv.number("frame-drop-count").unwrap_or(0.0);
            mpv.command(&format!("seek {target} absolute"));
            let asked = Instant::now();
            while mpv.number("time-pos").is_none_or(|t| (t - target).abs() > 1.0) || mpv.get("seeking").as_deref() == Some("yes") {
                assert!(asked.elapsed() < Duration::from_secs(30), "reaches {target}: at {:?}", mpv.number("time-pos"));
                wait(0.1);
            }
            let reached = asked.elapsed();
            let at = mpv.number("time-pos").unwrap();
            wait(3.0);
            let later = mpv.number("time-pos").unwrap();
            let sync = mpv.number("avsync").unwrap_or(0.0);
            shot(&format!("seek-{target}"));
            report.push(format!("{target} s: reached in {reached:?}, then {:.2} s in 3 s, A-V {:.3} s, {} frames dropped", later - at, sync, mpv.number("frame-drop-count").unwrap_or(0.0) - drops));
            assert!(later - at > 2.0, "plays on after the seek to {target}: {at} then {later}");
            assert!(sync.abs() < 0.1, "sound and pictures in sync after the seek to {target}: {sync}");
            assert_eq!(mpv.get("paused-for-cache").as_deref(), Some("no"));
        }
        report
    });
    let report = tokio::time::timeout(Duration::from_secs(300), playing).await.unwrap().unwrap();
    eprintln!("{}", report.join("\n"));
}
