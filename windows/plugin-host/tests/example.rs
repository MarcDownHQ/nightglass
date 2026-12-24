use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use nightglass_core::{Browser, Chapter, Config, Drm, Http, IptvError, KeySystem, LicenseKind, LicenseRequest, Manifest, Media, Providers, Relay};
use nightglass_plugin_host::Host;
use wiremock::matchers::{body_bytes, header, header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn example() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| build(&[], "target"))
}

/// The example without its optional interfaces, as a plugin that needs neither `filter` nor `license`.
fn bare() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| build(&["--no-default-features"], "target/bare"))
}

/// The example as built against contract 0.5.0, which exported `filter` and `license` from its world.
fn built_for_0_5() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/example-0.5.0.wasm")
}

/// The example as built against contract 0.6.0, before `sharing`.
fn built_for_0_6_0() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/example-0.6.0.wasm")
}

fn build(args: &[&str], target: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin-example");
    let status = Command::new(env!("CARGO"))
        .args(["build", "--release", "--quiet", "--target", "wasm32-wasip2", "--target-dir", target])
        .args(args)
        .current_dir(&dir)
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .expect("cargo");
    assert!(status.success(), "building the example plugin failed (rustup target add wasm32-wasip2?)");
    dir.join(target).join("wasm32-wasip2/release/nightglass_plugin_example.wasm")
}

fn config(pairs: &[(&str, &str)]) -> Config {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[tokio::test]
async fn describes_itself() {
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let info = plugin.info();
    assert_eq!(info.id, "json-list");
    assert_eq!(info.fields.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["url", "token", "browser", "live", "pending"]);
}

#[tokio::test]
async fn loads_a_catalog_through_the_host() {
    let server = MockServer::start().await;
    let body = r#"{"channels": [
        {"name": "One", "url": "http://s.test/1.ts", "group": "News", "programmes": [
            {"start": 100, "end": 200, "title": "Morning"},
            {"start": 300, "end": 300, "title": "Empty"}
        ]},
        {"name": "Broken", "url": "not an address"}
    ], "epg": "http://s.test/epg.xml"}"#;
    Mock::given(path("/list.json"))
        .and(header("authorization", "Bearer t0ken"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let url = format!("{}/list.json", server.uri());
    let catalog = plugin.catalog(&config(&[("url", &url), ("token", "t0ken")])).await.unwrap();
    assert_eq!(catalog.channels.len(), 1);
    assert_eq!(catalog.channels[0].group.as_deref(), Some("News"));
    assert_eq!(catalog.epg_url.unwrap().as_str(), "http://s.test/epg.xml");
    assert_eq!(catalog.channels[0].epg_id.as_deref(), Some("http://s.test/1.ts"));
    let titles: Vec<_> = catalog.programmes.iter().map(|p| (p.channel.as_str(), p.title.as_str())).collect();
    assert_eq!(titles, [("http://s.test/1.ts", "Morning")], "an entry that ends when it starts is dropped");
}

#[tokio::test]
async fn browsers_for_the_list_and_the_streams() {
    let server = MockServer::start().await;
    Mock::given(path("/list.json"))
        .and(header_regex("user-agent", "Chrome/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"channels": [{"name": "One", "url": "http://s.test/1.m3u8"}]}"#))
        .mount(&server)
        .await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let url = format!("{}/list.json", server.uri());
    let chrome = config(&[("url", &url), ("browser", "Chrome")]);
    let catalog = plugin.catalog(&chrome).await.unwrap();
    let channel = &catalog.channels[0];
    let playback = plugin.stream_url(&chrome, channel).await.unwrap();
    assert_eq!(playback.url.as_str(), "http://s.test/1.m3u8");
    assert_eq!(playback.relay, Some(Relay { browser: Some(Browser::Chrome), filter: false }));
    assert_eq!(plugin.stream_url(&config(&[("url", &url)]), channel).await.unwrap().relay, None);
    assert_eq!(plugin.stream_url(&config(&[("browser", "lynx")]), channel).await.unwrap_err(), IptvError::Setting("browser".into()));
}

#[tokio::test]
async fn movies_and_episodes_resolve_at_play_time() {
    let server = MockServer::start().await;
    let body = r#"{"channels": [],
        "movies": [{"name": "Film", "url": "https://s.test/video.mp4", "audio": "https://s.test/audio.m4a"}],
        "series": [{"name": "JT", "episodes": [
            {"title": "JT 20h", "url": "https://s.test/jt.m3u8", "aired": 1795300000},
            {"title": "Pilot", "url": "https://s.test/pilot.m3u8", "season": 1, "number": 1}
        ]}]}"#;
    Mock::given(path("/list.json")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let url = format!("{}/list.json", server.uri());
    let chrome = config(&[("url", &url), ("browser", "chrome")]);
    let catalog = plugin.catalog(&chrome).await.unwrap();
    let movie = &catalog.movies[0];
    assert!(url::Url::parse(&movie.stream).is_err(), "the plugin's own text: {}", movie.stream);
    let playback = plugin.movie_url(&chrome, movie).await.unwrap();
    assert_eq!(playback.url.as_str(), "https://s.test/video.mp4");
    assert_eq!(playback.tracks.iter().map(|t| t.url.as_str()).collect::<Vec<_>>(), ["https://s.test/audio.m4a"]);
    assert_eq!(playback.relay, Some(Relay { browser: Some(Browser::Chrome), filter: false }));

    let series = &catalog.series[0];
    let episodes = plugin.episodes(&chrome, series).await.unwrap();
    let dated: Vec<_> = episodes.iter().map(|e| (e.title.as_str(), e.season, e.number, e.aired)).collect();
    assert_eq!(dated, [("JT 20h", None, None, Some(1_795_300_000)), ("Pilot", Some(1), Some(1), None)]);
    let playback = plugin.episode_url(&chrome, series, &episodes[0]).await.unwrap();
    assert_eq!(playback.url.as_str(), "https://s.test/jt.m3u8");
}

#[tokio::test]
async fn chapters_reach_the_playback() {
    let server = MockServer::start().await;
    let body = r#"{"channels": [], "movies": [{"name": "Film", "url": "https://s.test/video.mp4", "chapters": [
        {"start": 0, "title": "Opening"}, {"start": 754.5, "title": "The heist"}
    ]}]}"#;
    Mock::given(path("/list.json")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let config = config(&[("url", &format!("{}/list.json", server.uri()))]);
    let catalog = plugin.catalog(&config).await.unwrap();
    let playback = plugin.movie_url(&config, &catalog.movies[0]).await.unwrap();
    assert_eq!(playback.chapters, [Chapter { start: 0.0, title: "Opening".into() }, Chapter { start: 754.5, title: "The heist".into() }]);
    assert!(playback.tracks.is_empty());
}

#[tokio::test]
async fn a_protected_channel_gets_its_license_through_the_plugin() {
    licenses(example()).await;
}

#[tokio::test]
async fn a_plugin_built_for_0_5_0_still_gets_licenses_and_filters() {
    let plugin = built_for_0_5();
    licenses(&plugin).await;
    filters(&plugin).await;
}

#[tokio::test]
async fn a_plugin_built_for_0_6_0_still_gets_licenses_and_filters() {
    let plugin = built_for_0_6_0();
    licenses(&plugin).await;
    filters(&plugin).await;
}

async fn licenses(plugin: &Path) {
    let server = MockServer::start().await;
    let license = format!("{}/license", server.uri());
    let body = format!(
        r#"{{"channels": [
            {{"name": "Clear", "url": "https://s.test/clear.m3u8"}},
            {{"name": "Locked", "url": "https://s.test/locked.mpd?token=1", "protected": true, "license": "{license}"}},
            {{"name": "Keyless", "url": "https://s.test/keyless.m3u8", "protected": true}}
        ], "movies": [{{"name": "Film", "url": "https://s.test/film.m3u8", "protected": true, "license": "{license}"}}]}}"#
    );
    Mock::given(path("/list.json")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
    Mock::given(method("POST"))
        .and(path("/license"))
        .and(header("content-type", "application/octet-stream"))
        .and(body_bytes(vec![0x08, 0x04]))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0xca, 0xfe]))
        .mount(&server)
        .await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(plugin).await.unwrap();
    let config = config(&[("url", &format!("{}/list.json", server.uri()))]);
    let catalog = plugin.catalog(&config).await.unwrap();
    assert_eq!(catalog.channels.iter().map(|c| c.protected).collect::<Vec<_>>(), [false, true, true]);
    assert!(catalog.movies[0].protected);

    assert_eq!(plugin.stream_url(&config, &catalog.channels[0]).await.unwrap().drm, None);
    let playback = plugin.stream_url(&config, &catalog.channels[1]).await.unwrap();
    let drm = Drm { key_system: KeySystem::Widevine, manifest: Manifest::Dash, certificate: None, pssh: None, context: "https://s.test/locked.mpd?token=1".into() };
    assert_eq!(playback.drm, Some(drm.clone()));
    assert_eq!(plugin.movie_url(&config, &catalog.movies[0]).await.unwrap().drm.map(|d| d.manifest), Some(Manifest::Hls));

    let request = LicenseRequest { kind: LicenseKind::Certificate, challenge: vec![0x08, 0x04], url: playback.url.clone(), context: drm.context };
    assert_eq!(plugin.license(&config, &request).await.unwrap(), [0xca, 0xfe]);
    let keyless = LicenseRequest { context: "https://s.test/keyless.m3u8".into(), ..request.clone() };
    assert!(matches!(plugin.license(&config, &keyless).await, Err(IptvError::BadResponse(_))), "no license server for it");
    let refused = LicenseRequest { challenge: vec![1], ..request };
    assert_eq!(plugin.license(&config, &refused).await.unwrap_err(), IptvError::Http(404));
}

#[tokio::test]
async fn filters_round_trip() {
    filters(example()).await;
}

async fn filters(plugin: &Path) {
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(plugin).await.unwrap();
    let media = Media { content_type: Some("video/mp2t".into()), body: vec![0x47; 1 << 20] };
    let url = url::Url::parse("http://s.test/seg.ts").unwrap();
    assert_eq!(plugin.filter(&Config::new(), &url, media.clone()).await.unwrap(), media);
}

#[tokio::test]
async fn a_plugin_without_the_optional_interfaces_loads_and_refuses_them() {
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(bare()).await.unwrap();
    assert_eq!(plugin.info().id, "json-list");
    let url = url::Url::parse("http://s.test/seg.ts").unwrap();
    let filtered = plugin.filter(&Config::new(), &url, Media { content_type: None, body: Vec::new() }).await;
    assert_eq!(filtered.unwrap_err(), IptvError::Plugin("the plugin has no filter interface".into()));
    let request = LicenseRequest { kind: LicenseKind::Request, challenge: Vec::new(), url: url::Url::parse("https://s.test/a.mpd").unwrap(), context: String::new() };
    assert_eq!(plugin.license(&Config::new(), &request).await.unwrap_err(), IptvError::Plugin("the plugin has no license interface".into()));
}

#[tokio::test]
async fn errors_come_back_typed() {
    let server = MockServer::start().await;
    Mock::given(path("/list.json")).respond_with(ResponseTemplate::new(401)).mount(&server).await;
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let url = format!("{}/list.json", server.uri());
    assert_eq!(plugin.catalog(&config(&[("url", &url)])).await.unwrap_err(), IptvError::AuthFailed);
    assert_eq!(plugin.catalog(&Config::new()).await.unwrap_err(), IptvError::Setting("url".into()));
    let local = plugin.catalog(&config(&[("url", "file:///etc/hosts")])).await.unwrap_err();
    assert!(matches!(local, IptvError::Network(_)), "{local:?}");
}

#[tokio::test]
async fn a_pending_sign_in_comes_back_as_a_prompt() {
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let IptvError::ActionRequired(prompt) = plugin.catalog(&config(&[("url", "http://s.test/list.json"), ("pending", "yes")])).await.unwrap_err() else { panic!("not a prompt") };
    assert_eq!(prompt.url.as_ref().map(url::Url::as_str), Some("https://example.com/activate"));
    assert_eq!((prompt.code.as_deref(), prompt.retry_in), (Some("WDJB-MJHT"), Some(5)));
    assert!(!prompt.message.is_empty());
}

#[tokio::test]
async fn a_folder_of_plugins() {
    let dir = std::env::temp_dir().join(format!("nightglass-plugins-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(example(), dir.join("a.wasm")).unwrap();
    std::fs::copy(example(), dir.join("b.wasm")).unwrap();
    std::fs::write(dir.join("c.wasm"), b"not wasm").unwrap();
    std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();
    let host = Host::new(&Http::new()).unwrap();
    let mut providers = Providers::builtin(&Http::new());
    let status = host.load_dir(&dir, &mut providers).await;
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(status.iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["a.wasm", "b.wasm", "c.wasm"]);
    assert_eq!(status[0].provider.as_deref(), Some("JSON list"));
    assert_eq!(status[0].id.as_deref(), Some("json-list"));
    let update = status[0].update.as_ref().unwrap();
    assert_eq!(update.version.to_string(), "0.1.0");
    assert_eq!(update.manifest.as_str(), "https://example.org/update.json");
    assert_eq!(serde_json::to_value(update).unwrap(), serde_json::json!({"version": "0.1.0"}));
    assert!(status[1..].iter().all(|p| p.update.is_none()));
    for path in [bare(), &built_for_0_5(), &built_for_0_6_0()] {
        assert!(nightglass_plugin_host::UpdateSource::read(path).is_none());
    }
    assert!(status[1].error.as_deref().unwrap().contains("already exists"));
    assert!(status[2].error.is_some());
    assert!(providers.get("json-list").is_ok());
}

#[test]
fn installs_a_plugin_under_its_own_name_and_replaces_it() {
    let root = std::env::temp_dir().join(format!("nightglass-install-{}", std::process::id()));
    let (from, dir) = (root.join("from"), root.join("plugins"));
    std::fs::create_dir_all(&from).unwrap();
    std::fs::write(from.join("mine.wasm"), b"one").unwrap();
    assert_eq!(nightglass_plugin_host::install(&from.join("mine.wasm"), &dir).unwrap(), "mine.wasm");
    std::fs::write(from.join("mine.wasm"), b"two").unwrap();
    nightglass_plugin_host::install(&from.join("mine.wasm"), &dir).unwrap();
    let installed = std::fs::read(dir.join("mine.wasm")).unwrap();
    let files = std::fs::read_dir(&dir).unwrap().count();
    nightglass_plugin_host::install(&dir.join("mine.wasm"), &dir).unwrap();
    let onto_itself = std::fs::read(dir.join("mine.wasm")).unwrap();
    std::fs::write(from.join("notes.txt"), b"").unwrap();
    let not_wasm = nightglass_plugin_host::install(&from.join("notes.txt"), &dir);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!((installed.as_slice(), files, onto_itself.as_slice()), (&b"two"[..], 1, &b"two"[..]));
    assert!(not_wasm.is_err());
}

#[test]
fn uninstalls_only_a_plugin_of_the_folder() {
    let root = std::env::temp_dir().join(format!("nightglass-uninstall-{}", std::process::id()));
    let dir = root.join("plugins");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mine.wasm"), b"").unwrap();
    std::fs::write(root.join("outside.wasm"), b"").unwrap();
    std::fs::write(dir.join("notes.txt"), b"").unwrap();
    let refused = ["../outside.wasm", "notes.txt", ""].map(|f| nightglass_plugin_host::uninstall(&dir, f).is_err());
    nightglass_plugin_host::uninstall(&dir, "mine.wasm").unwrap();
    let (gone, outside) = (!dir.join("mine.wasm").exists(), root.join("outside.wasm").exists());
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(refused, [true; 3]);
    assert!(gone && outside);
}

#[tokio::test]
async fn keeps_the_list_across_launches() {
    let server = MockServer::start().await;
    Mock::given(path("/list.json"))
        .and(header("if-none-match", "\"v1\""))
        .respond_with(ResponseTemplate::new(304))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(path("/list.json"))
        .respond_with(ResponseTemplate::new(200).insert_header("etag", "\"v1\"").set_body_string(r#"{"channels": [{"name": "One", "url": "http://s.test/1.ts"}]}"#))
        .expect(1)
        .mount(&server)
        .await;
    let data = std::env::temp_dir().join(format!("nightglass-plugin-data-{}-{}", std::process::id(), server.address().port()));
    let _ = std::fs::remove_dir_all(&data);
    let url = format!("{}/list.json", server.uri());
    for _ in 0..2 {
        let host = Host::new(&Http::new()).unwrap().with_data_dir(data.clone());
        let plugin = host.load(example()).await.unwrap();
        let catalog = plugin.catalog(&config(&[("url", &url)])).await.unwrap();
        assert_eq!(catalog.channels[0].name, "One");
    }
    std::fs::remove_dir_all(data).unwrap();
}

#[tokio::test]
async fn a_plugin_keeps_its_private_channels_from_being_passed_on() {
    let server = MockServer::start().await;
    let body = r#"{"channels": [{"name": "Open", "url": "http://s.test/open.m3u8"}, {"name": "Kept", "url": "http://s.test/kept.m3u8", "private": true}]}"#;
    Mock::given(path("/list.json")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
    let host = Host::new(&Http::new()).unwrap();
    let url = format!("{}/list.json", server.uri());
    let config = config(&[("url", &url)]);
    let plugin = host.load(example()).await.unwrap();
    let channels = plugin.catalog(&config).await.unwrap().channels;
    let channel = |name: &str| channels.iter().find(|c| c.name == name).unwrap();
    assert!(plugin.shareable(&config, channel("Open")).await);
    assert!(!plugin.shareable(&config, channel("Kept")).await);
    let bare = host.load(bare()).await.unwrap();
    assert!(bare.shareable(&config, channel("Kept")).await, "without the sharing interface, every clear stream may be passed on");
}

#[tokio::test]
async fn live_is_available_before_replays_and_older_components_still_load() {
    let server = MockServer::start().await;
    let body = r#"{"channels":[{"name":"One","url":"https://s.test/1.ts"}],"movies":[{"name":"Film","url":"https://s.test/film.mp4"}],"series":[{"name":"Show","episodes":[]}]}"#;
    Mock::given(path("/list")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
    Mock::given(path("/live"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"channels":[{"name":"One","url":"https://s.test/1.ts"}]}"#))
        .expect(1)
        .mount(&server)
        .await;
    let settings = config(&[("url", &format!("{}/list", server.uri())), ("live", &format!("{}/live", server.uri()))]);
    let host = Host::new(&Http::new()).unwrap();
    let plugin = host.load(example()).await.unwrap();
    let updates = std::sync::Mutex::new(Vec::new());
    let complete = plugin.catalog_with_progress(&settings, &|event| updates.lock().unwrap().push(event)).await.unwrap();
    let events = updates.into_inner().unwrap();
    assert_eq!(events.len(), 1);
    let first = &events[0];
    assert_eq!((first.completed, first.total, first.service.as_str()), (0, 1, "JSON list"));
    let live = first.live.as_ref().unwrap();
    assert_eq!(live.channels.len(), 1);
    assert!(live.movies.is_empty() && live.series.is_empty());
    assert_eq!((complete.movies.len(), complete.series.len()), (1, 1));
    assert_eq!(complete, plugin.catalog(&settings).await.unwrap());
    let single = config(&[("url", &format!("{}/list", server.uri()))]);
    let once = plugin.catalog_with_progress(&single, &|_| panic!("single file has no batches")).await.unwrap();
    assert_eq!(once, complete);

    for path in [bare().to_owned(), built_for_0_6_0(), built_for_0_5()] {
        let legacy = host.load(&path).await.unwrap();
        let catalog = legacy.catalog_with_progress(&settings, &|_| panic!("unexpected batch")).await.unwrap();
        assert_eq!(catalog.channels.len(), 1);
    }
}
