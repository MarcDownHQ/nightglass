use super::*;
use nightglass_core::{BoxFuture, Catalog, Drm, Http, KeySystem, Manifest, ProviderInfo, Track};
use std::fs;
use tokio::sync::oneshot;
use url::Url;

const TV: &str = "0123456789abcdef";

struct Fake {
    allow: bool,
    playback: Playback,
}

impl Provider for Fake {
    fn info(&self) -> &ProviderInfo {
        unreachable!()
    }

    fn catalog<'a>(&'a self, _: &'a Config) -> BoxFuture<'a, nightglass_core::Result<Catalog>> {
        unreachable!()
    }

    fn shareable<'a>(&'a self, _: &'a Config, _: &'a Channel) -> BoxFuture<'a, bool> {
        Box::pin(async { self.allow })
    }

    fn stream_url<'a>(&'a self, _: &'a Config, channel: &'a Channel) -> BoxFuture<'a, nightglass_core::Result<Playback>> {
        assert!(self.allow && !channel.protected);
        Box::pin(async { Ok(self.playback.clone()) })
    }
}

fn channel() -> Channel {
    serde_json::from_value(serde_json::json!({
        "id": "live", "name": "News", "stream": "https://example.test/live.m3u8",
        "headers": {"X-Feed": "main", "x-view": "channel"}
    })).unwrap()
}

fn provider() -> Fake {
    let mut playback = Playback::from(channel().stream);
    playback.headers.insert("X-View".into(), "provider".into());
    Fake { allow: true, playback }
}

async fn input() -> Result<Input> {
    resolve(Arc::new(provider()), Config::new(), channel()).await
}

#[tokio::test]
async fn respects_protection_provider_veto_and_resolved_stream_policy() {
    let mut veto = provider();
    veto.allow = false;
    let mut drm = provider();
    drm.playback.drm = Some(Drm { key_system: KeySystem::Widevine, manifest: Manifest::Dash, certificate: None, pssh: None, context: String::new() });
    let mut track = provider();
    track.playback.tracks.push(Track { url: channel().stream, language: None, title: None });
    let mut protocol = provider();
    protocol.playback.url = Url::parse("rtsp://example.test/live").unwrap();
    for (provider, channel) in [
        (provider(), Channel { protected: true, ..channel() }),
        (veto, channel()), (drm, channel()), (track, channel()), (protocol, channel()),
    ] {
        assert!(matches!(resolve(Arc::new(provider), Config::new(), channel).await, Err("blocked")));
    }
    let headers = input().await.unwrap().playback.headers;
    assert_eq!(headers.len(), 2);
    assert_eq!(headers["X-View"], "provider");
    assert_eq!(headers["X-Feed"], "main");
}

fn script(dir: &Path, body: &str) -> std::path::PathBuf {
    let path = dir.join(HELPER);
    let source = path.with_extension("source");
    fs::write(&source, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    // Written here, it could still be open in a process another test is starting, and Linux would refuse to run it.
    assert!(std::process::Command::new("install").args(["-m", "700"]).arg(&source).arg(&path).status().unwrap().success());
    path
}

#[tokio::test]
async fn rejects_bad_pairing_data_and_failed_helpers() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(spawn(&dir.path().join(HELPER), &["list"]), Err("missing")));
    for body in [
        "printf '[]'; exit 1",
        "printf 'invalid'",
        r#"printf '[{"id":"0123456789abcdeF","name":"TV"}]'"#,
        r#"printf '[{"id":"--help","name":"TV"}]'"#,
        r#"printf '[{"id":"0123456789abcdef","name":"  "}]'"#,
        r#"printf '[{"id":"0123456789abcdef","name":"TV"},{"id":"0123456789abcdef","name":"TV2"}]'"#,
        "printf '%70000s[]' ''",
    ] {
        let path = script(dir.path(), body);
        assert!(matches!(list(spawn(&path, &["list"]).unwrap()).await, Err("helper")));
    }
    let empty = script(dir.path(), "printf '[]'");
    assert!(list(spawn(&empty, &["list"]).unwrap()).await.unwrap().is_empty());
}

async fn paired(cast: &Cast, dir: &Path, body: &str) -> std::path::PathBuf {
    let path = script(dir, &format!(r#"
if [ "$1" = list ]; then
    printf '[{{"id":"{TV}","name":"Living room"}}]\n'
    exit 0
fi
[ "$#" = 2 ] && [ "$1" = cast ] && [ "$2" = {TV} ] || exit 1
IFS= read -r url
printf '%s' "$url" > "$0.input"
{body}"#));
    let tvs = cast.list("now".into(), || spawn(&path, &["list"])).await.unwrap();
    assert_eq!(tvs[0].name, "Living room");
    path
}

#[tokio::test]
async fn passes_only_private_relay_on_stdin_then_stops_on_eof_and_retires_it() {
    let cast = Cast::default();
    let relay = RelayServer::new(Http::new());
    relay.keep_pools(true);
    let dir = tempfile::tempdir().unwrap();
    let path = paired(&cast, dir.path(), r#"
printf 'ready\n'
if IFS= read -r extra; then exit 1; fi
printf 'closed' > "$0.eof""#).await;
    cast.prepare("now", input()).await.unwrap();
    assert_eq!(cast.run("now", "aaaaaaaaaaaaaaaa", &relay, || unreachable!(), || unreachable!()).await, Err("helper"));
    let (ready, started) = oneshot::channel();
    let running = cast.run("now", TV, &relay, || spawn(&path, &["cast", TV]), || ready.send(()).map_err(|_| "stopped"));
    let stop = async {
        started.await.unwrap();
        let local = fs::read_to_string(path.with_extension("input")).unwrap();
        assert!(local.starts_with("http://127.0.0.1:"));
        assert!(!local.contains("example.test"));
        assert!(relay.new_load(&local).is_some());
        assert!(relay.pool(&local).is_none());
        cast.stop(Some("previous"));
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(!path.with_extension("eof").exists());
        cast.shutdown().await;
        assert!(path.with_extension("eof").exists());
        assert!(relay.new_load(&local).is_none());
    };
    let (result, ()) = timeout(Duration::from_secs(3), async { tokio::join!(running, stop) }).await.unwrap();
    assert_eq!(result, Ok(()));
}

#[tokio::test]
async fn cleans_up_after_failed_handshake_and_disconnect() {
    for (body, error) in [
        ("exit 1", "connect"),
        ("printf 'error\\n'", "connect"),
        ("printf 'ready\\n'; exit 1", "disconnected"),
    ] {
        let cast = Cast::default();
        let relay = RelayServer::new(Http::new());
        let dir = tempfile::tempdir().unwrap();
        let path = paired(&cast, dir.path(), body).await;
        cast.prepare("now", input()).await.unwrap();
        let result = cast.run("now", TV, &relay, || spawn(&path, &["cast", TV]), || Ok(())).await;
        assert_eq!(result, Err(error));
        assert!(lock(&cast.session).is_none());
        let local = fs::read_to_string(path.with_extension("input")).unwrap();
        assert!(relay.new_load(&local).is_none());
    }
}

#[tokio::test]
async fn cancellation_interrupts_resolution_and_an_unresponsive_sender() {
    let cast = Cast::default();
    let relay = RelayServer::new(Http::new());
    let dir = tempfile::tempdir().unwrap();
    let path = paired(&cast, dir.path(), "printf 'ready\\n'; exec sleep 60").await;
    let (result, ()) = tokio::join!(
        cast.prepare("now", std::future::pending()),
        async { tokio::task::yield_now().await; cast.stop(None); }
    );
    assert_eq!(result, Err("stopped"));
    assert_eq!(cast.prepare("now", input()).await, Err("stopped"));
    cast.list("again".into(), || spawn(&path, &["list"])).await.unwrap();
    cast.prepare("again", input()).await.unwrap();
    let (ready, started) = oneshot::channel();
    let (spawned, child) = oneshot::channel();
    let run = cast.run("again", TV, &relay, || {
        let child = spawn(&path, &["cast", TV])?;
        spawned.send(child.id().unwrap()).unwrap();
        Ok(child)
    }, || ready.send(()).map_err(|_| "stopped"));
    let close = async {
        started.await.unwrap();
        let pid = child.await.unwrap();
        cast.shutdown().await;
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    };
    let (result, ()) = timeout(Duration::from_secs(3), async { tokio::join!(run, close) }).await.unwrap();
    assert_eq!(result, Ok(()));
}

#[tokio::test]
async fn handoff_stays_blocked_until_an_outstanding_cast_request_finishes() {
    let cast = Cast::default();
    let relay = RelayServer::new(Http::new());
    let dir = tempfile::tempdir().unwrap();
    let path = paired(&cast, dir.path(), "printf 'ready\\n'; read extra || exit 0").await;
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut resolved = input().await.unwrap();
    resolved.playback.url = Url::parse(&format!("http://{}/live.ts", upstream.local_addr().unwrap())).unwrap();
    cast.prepare("now", async { Ok(resolved) }).await.unwrap();
    let (ready, started) = oneshot::channel();
    let run = cast.run("now", TV, &relay, || spawn(&path, &["cast", TV]), || ready.send(()).map_err(|_| "stopped"));
    let handoff = async {
        started.await.unwrap();
        let local = fs::read_to_string(path.with_extension("input")).unwrap();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let request = tokio::spawn(client.get(&local).send());
        let (mut socket, _) = upstream.accept().await.unwrap();
        assert!(!cast.shutdown().await);
        assert!(relay.new_load(&local).is_none());
        assert!(!cast.shutdown().await);
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nts").await.unwrap();
        assert_eq!(request.await.unwrap().unwrap().bytes().await.unwrap(), "ts");
        assert!(cast.shutdown().await);
    };
    let (result, ()) = timeout(Duration::from_secs(15), async { tokio::join!(run, handoff) }).await.unwrap();
    assert_eq!(result, Ok(()));
}
