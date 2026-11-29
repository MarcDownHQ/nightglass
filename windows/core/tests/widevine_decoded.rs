//! A real Widevine stream through Google's CDM and its decoder: Axinom's public DASH test vector (1080p H.264, one
//! key), its licence from Axinom's test server with the token Axinom publishes for it. Google's desktop CDM releases
//! its video only decoded, so the relay must hand over a `nightglass-cdm://` stream: pictures and sound in Matroska.
//! Set `NIGHTGLASS_WIDEVINE_CDM` to a `libwidevinecdm` file and `NIGHTGLASS_NETWORK_TESTS` to run it.
//! `NIGHTGLASS_DECODED_FIFO` names a FIFO the stream is copied into as it is read, for a player to show it;
//! `NIGHTGLASS_DECODED_SECONDS` how long to read (12 s), `NIGHTGLASS_DECODED_SHOWN` the height shown (720, 0 for the full player).

use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nightglass_core::{BoxFuture, Catalog, Config, Http, KeySystem, LicenseRequest, Manifest, Playback, Provider, ProviderInfo, RelayServer, Request, Result, decoded};
use nightglass_drm::client::{Backend, Helper};
use url::Url;

const MANIFEST: &str = "https://media.axprod.net/TestVectors/Dash/protected_dash_1080p_h264_singlekey/manifest.mpd";
const LICENSE: &str = "https://drm-widevine-licensing.axprod.net/AcquireLicense";
/// Published by Axinom with the test vector (github.com/Axinom/public-test-vectors).
const TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJ2ZXJzaW9uIjogMSwKImNvbV9rZXlfaWQiOiAiZjM0ZjgzZWMtZTQyNS00OTYzLWExODMtYjRkNDAwYmNlNDQ0IiwKIm1lc3NhZ2UiOiB7CiAgInR5cGUiOiAiZW50aXRsZW1lbnRfbWVzc2FnZSIsCiAgInZlcnNpb24iOiAyLAogICJsaWNlbnNlIjogewogICAgImFsbG93X3BlcnNpc3RlbmNlIjogdHJ1ZQogIH0sCiAgImNvbnRlbnRfa2V5c19zb3VyY2UiOiB7CiAgICAiaW5saW5lIjogWwogICAgICB7CiAgICAgICAgImlkIjogIjQwNjBhODY1LTg4NzgtNDI2Ny05Y2JmLTkxYWU1YmFlMWU3MiIsCiAgICAgICAgImVuY3J5cHRlZF9rZXkiOiAieE5LNVNvRzRseGdHbGpRY2ZMOVRXQT09IiwKICAgICAgICAiaXYiOiAiTkJOYUpPcGI3MnNTYzBkSXFJejJQdz09IiwKICAgICAgICAidXNhZ2VfcG9saWN5IjogIlBvbGljeSBBIgogICAgICB9CiAgICBdCiAgfSwKICAiY29udGVudF9rZXlfdXNhZ2VfcG9saWNpZXMiOiBbCiAgICB7CiAgICAgICJuYW1lIjogIlBvbGljeSBBIiwKICAgICAgInBsYXlyZWFkeSI6IHsKICAgICAgICAibWluX2RldmljZV9zZWN1cml0eV9sZXZlbCI6IDE1MCwKICAgICAgICAicGxheV9lbmFibGVycyI6IFsKICAgICAgICAgICI3ODY2MjdEOC1DMkE2LTQ0QkUtOEY4OC0wOEFFMjU1QjAxQTciCiAgICAgICAgXQogICAgICB9CiAgICB9CiAgXQp9fQ.3Ti5rkzgw77GOXIpZWqNBUX16DXvph_NiJPCejrDStA";

struct Axinom {
    info: ProviderInfo,
    http: Http,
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
            let headers = vec![("X-AxDRM-Message".into(), TOKEN.into()), ("Content-Type".into(), "application/octet-stream".into())];
            let request = Request { method: "POST".into(), url: Url::parse(LICENSE).unwrap(), headers, body: Some(request.challenge.clone()), browser: None };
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
        let mut value = u64::from(if keep_marker { first } else { first & (0xff >> length) });
        for byte in stream(length - 1) {
            value = (value << 8) | u64::from(byte);
        }
        value
    };
    loop {
        let id = vint(stream, true);
        let size = vint(stream, false) as usize;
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

#[tokio::test(flavor = "multi_thread")]
async fn axinom_video_plays_through_google_s_decoder() {
    let (Some(cdm), Some(_)) = (std::env::var_os("NIGHTGLASS_WIDEVINE_CDM"), std::env::var_os("NIGHTGLASS_NETWORK_TESTS")) else {
        eprintln!("NIGHTGLASS_WIDEVINE_CDM or NIGHTGLASS_NETWORK_TESTS unset: skipped");
        return;
    };
    assert!(helper().exists(), "build nightglass-cdm first, or set NIGHTGLASS_CDM_HELPER");
    let http = Http::new();
    let info = ProviderInfo { id: "axinom".into(), name: "Axinom".into(), fields: Vec::new(), resolves_streams: true, presets: Vec::new() };
    let provider = Arc::new(Axinom { info, http: http.clone() });
    let mut playback = Playback::from(Url::parse(MANIFEST).unwrap());
    playback.drm = Some(nightglass_core::Drm { key_system: KeySystem::Widevine, manifest: Manifest::Dash, certificate: None, pssh: None, context: String::new() });
    let relay = RelayServer::new(http);
    let shown = std::env::var("NIGHTGLASS_DECODED_SHOWN").ok().and_then(|s| s.parse().ok()).unwrap_or(720);
    let started = Instant::now();
    let helper = Helper::start(&Backend::native(helper(), cdm)).await.unwrap();
    helper.initialize().await.unwrap();
    let opened = relay.open_protected_shown(provider, Config::new(), playback, Arc::new(helper), (shown > 0).then_some(shown)).await.unwrap();
    assert_eq!(opened.url.scheme(), decoded::SCHEME, "{}", opened.url);
    let address = opened.url.to_string();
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
        let header = take(4);
        assert_eq!(header, [0x1A, 0x45, 0xDF, 0xA3]);
        let seconds: u64 = std::env::var("NIGHTGLASS_DECODED_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let (mut pictures, mut sound, mut last, mut lumas) = (0, 0, None, Vec::new());
        while pictures < 25 * seconds {
            let (track, timestamp, frame) = next_block(&mut take);
            if track == 1 {
                pictures += 1;
                assert!(last.is_none_or(|l| timestamp > l), "pictures in order: {timestamp} after {last:?}");
                last = Some(timestamp);
                lumas.push(frame[..frame.len() * 2 / 3].iter().map(|&y| u64::from(y)).sum::<u64>() / (frame.len() as u64 * 2 / 3));
            } else {
                sound += 1;
            }
        }
        (pictures, sound, last, lumas)
    });
    let (pictures, sound, last, lumas) = tokio::time::timeout(Duration::from_secs(300), read).await.unwrap().unwrap();
    eprintln!("{pictures} pictures and {sound} sound frames up to {last:?} µs in {:?}; mean luma every second {:?}", started.elapsed(), lumas.iter().step_by(25).collect::<Vec<_>>());
    assert!(sound > 0, "sound came along");
    assert!(lumas.windows(2).any(|w| w[0] != w[1]), "the picture moves");
}
