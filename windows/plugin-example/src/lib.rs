//! Channels, movies and series listed in a JSON file:
//! `{"channels": [{"name", "url", "logo"?, "group"?, "epgId"?, "programmes"?}], "movies"?: [{"name", "url", "audio"?,
//! "chapters"?}], "series"?: [{"name", "episodes": [{"title", "url", "season"?, "number"?, "aired"?}]}], "epg"?}`, where a
//! programme is `{"start", "end", "title", "desc"?}`, a chapter `{"start", "title"}` in seconds and `aired` in Unix
//! seconds. A movie's `audio` is played alongside its video.
//! `live` can point at a small public copy of the channel list to show while the full list loads.
//! With the `browser` setting, the list and the streams are fetched with that browser's handshake, the streams through
//! the app. A list served with an `ETag` is kept, and asked again with `If-None-Match`. With `pending` set to `yes`, the
//! catalog waits for a sign-in that never comes, to show the app's prompt.
//! A channel or a movie with `"protected": true` is played as a Widevine stream (DASH when its address ends in `.mpd`,
//! HLS otherwise), whose license requests are posted as is to its `"license"` address. One with `"private": true` is
//! never passed on to people watching together.

#![allow(clippy::too_many_arguments, reason = "the lowered signature wit-bindgen generates for the filter export")]

use serde::{Deserialize, Serialize};

use nightglass_plugin::http::{Request, send};
use nightglass_plugin::log::{Level, log};
use nightglass_plugin::storage;
use nightglass_plugin::types::{
    Browser, Catalog, Channel, Chapter, Config, Drm, Episode, Error, Field, FieldKind, KeySystem, Manifest, Movie, Playback, Programme, Prompt, ProviderInfo, Relay, Series, Track,
};
use nightglass_plugin::{Guest, export};

#[cfg(feature = "optional")]
const UPDATE: &str = concat!(
    r#"{"version":""#,
    env!("CARGO_PKG_VERSION"),
    r#"","manifest":"https://example.org/update.json"}"#,
);

#[cfg(feature = "optional")]
#[used]
#[unsafe(link_section = "nightglass.update")]
static UPDATE_SECTION: [u8; UPDATE.len()] = *UPDATE.as_bytes().first_chunk().unwrap();

struct JsonList;

#[derive(Serialize, Deserialize)]
struct Kept {
    etag: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    channels: Vec<Entry>,
    #[serde(default)]
    movies: Vec<Film>,
    #[serde(default)]
    series: Vec<Show>,
    epg: Option<String>,
}

#[derive(Deserialize)]
struct Film {
    name: String,
    url: String,
    audio: Option<String>,
    #[serde(default)]
    chapters: Vec<Mark>,
    #[serde(default)]
    protected: bool,
    #[cfg_attr(not(feature = "optional"), expect(dead_code, reason = "only the license interface reads it"))]
    license: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Mark {
    start: f64,
    title: String,
}

/// What a movie's stream holds, read back by `movie-url`.
#[derive(Serialize, Deserialize)]
struct Reel {
    url: String,
    audio: Option<String>,
    #[serde(default)]
    chapters: Vec<Mark>,
}

#[derive(Deserialize)]
struct Show {
    name: String,
    episodes: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    title: String,
    url: String,
    season: Option<i64>,
    number: Option<i64>,
    aired: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    name: String,
    url: String,
    logo: Option<String>,
    group: Option<String>,
    epg_id: Option<String>,
    #[serde(default)]
    programmes: Vec<Slot>,
    #[serde(default)]
    protected: bool,
    #[cfg_attr(not(feature = "optional"), expect(dead_code, reason = "only the license interface reads it"))]
    license: Option<String>,
    #[serde(default)]
    #[cfg_attr(not(feature = "optional"), expect(dead_code, reason = "only the sharing interface reads it"))]
    private: bool,
}

#[derive(Deserialize)]
struct Slot {
    start: i64,
    end: i64,
    title: String,
    desc: Option<String>,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

fn setting<'a>(config: &'a Config, key: &str) -> Option<&'a str> {
    config.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn browser(config: &Config) -> Result<Option<Browser>, Error> {
    match setting(config, "browser").map(|b| b.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => Ok(None),
        Some("chrome") => Ok(Some(Browser::Chrome)),
        Some("edge") => Ok(Some(Browser::Edge)),
        Some("firefox") => Ok(Some(Browser::Firefox)),
        Some("safari") => Ok(Some(Browser::Safari)),
        Some(_) => Err(Error::Setting("browser".into())),
    }
}

impl Guest for JsonList {
    fn describe() -> ProviderInfo {
        ProviderInfo {
            id: "json-list".into(),
            name: "JSON list".into(),
            fields: vec![
                Field { key: "url".into(), label: "List URL".into(), kind: FieldKind::Url, required: true, placeholder: Some("https://… .json".into()), default: None },
                Field { key: "token".into(), label: "Access token".into(), kind: FieldKind::Secret, required: false, placeholder: None, default: None },
                Field { key: "browser".into(), label: "Browser".into(), kind: FieldKind::Text, required: false, placeholder: Some("chrome, edge, firefox or safari".into()), default: None },
                #[cfg(feature = "optional")]
                Field { key: "live".into(), label: "Public live list URL".into(), kind: FieldKind::Url, required: false, placeholder: None, default: None },
                Field { key: "pending".into(), label: "Sign-in pending".into(), kind: FieldKind::Text, required: false, placeholder: Some("yes, to try the sign-in prompt".into()), default: None },
            ],
            resolves_streams: true,
            presets: Vec::new(),
        }
    }

    fn load_catalog(config: Config) -> Result<Catalog, Error> {
        if setting(&config, "pending").is_some_and(|p| p.trim().eq_ignore_ascii_case("yes")) {
            return Err(Error::ActionRequired(Prompt {
                message: "Sign in to JSON list on another device".into(),
                url: Some("https://example.com/activate".into()),
                code: Some("WDJB-MJHT".into()),
                retry_in: Some(5),
            }));
        }
        let list = list(&config)?;
        log(Level::Info, &format!("{} channels", list.channels.len()));
        let mut programmes = Vec::new();
        let mut channels = Vec::new();
        for (i, e) in list.channels.into_iter().enumerate() {
            let epg_id = e.epg_id.or_else(|| (!e.programmes.is_empty()).then(|| e.url.clone()));
            for show in e.programmes {
                let channel = epg_id.clone().unwrap_or_default();
                programmes.push(Programme { channel, start: show.start, end: show.end, title: show.title, desc: show.desc });
            }
            channels.push(Channel {
                id: e.url.clone(),
                name: e.name,
                number: Some(i as i64 + 1),
                group: e.group,
                logo: e.logo,
                epg_id,
                stream: e.url,
                headers: Vec::new(),
                catchup_window: None,
                protected: e.protected,
            });
        }
        let movies = list
            .movies
            .into_iter()
            .map(|m| {
                let stream = serde_json::to_string(&Reel { url: m.url.clone(), audio: m.audio, chapters: m.chapters }).expect("strings serialize");
                Movie { id: m.url, name: m.name, group: None, poster: None, stream, rating: None, plot: None, duration: None, available_until: None, protected: m.protected }
            })
            .collect();
        let series = list.series.into_iter().map(|s| Series { id: s.name.clone(), name: s.name, group: None, poster: None, rating: None, plot: None }).collect();
        Ok(Catalog { channels, movies, series, epg_url: list.epg, account: None, programmes })
    }

    fn stream_url(config: Config, channel: Channel) -> Result<Playback, Error> {
        let drm = channel.protected.then(|| widevine(&channel.stream));
        Ok(Playback { url: channel.stream, headers: Vec::new(), relay: relay(&config)?, tracks: Vec::new(), chapters: Vec::new(), drm })
    }

    fn movie_url(config: Config, movie: Movie) -> Result<Playback, Error> {
        let reel: Reel = serde_json::from_str(&movie.stream).map_err(|e| Error::BadResponse(e.to_string()))?;
        let tracks = reel.audio.into_iter().map(|url| Track { url, language: None, title: None }).collect();
        let chapters = reel.chapters.into_iter().map(|c| Chapter { start: c.start, title: c.title }).collect();
        let drm = movie.protected.then(|| widevine(&reel.url));
        Ok(Playback { url: reel.url, headers: Vec::new(), relay: relay(&config)?, tracks, chapters, drm })
    }

    fn episode_url(config: Config, _series: Series, episode: Episode) -> Result<Playback, Error> {
        Ok(Playback { url: episode.stream, headers: Vec::new(), relay: relay(&config)?, tracks: Vec::new(), chapters: Vec::new(), drm: None })
    }

    fn catchup_url(_config: Config, _channel: Channel, _start: i64, _end: i64) -> Result<Playback, Error> {
        Err(Error::BadResponse("no replay on this source".into()))
    }

    fn episodes(config: Config, series: Series) -> Result<Vec<Episode>, Error> {
        let show = list(&config)?.series.into_iter().find(|s| s.name == series.id);
        let parts = show.map(|s| s.episodes).unwrap_or_default();
        Ok(parts
            .into_iter()
            .map(|p| Episode { id: p.url.clone(), title: p.title, season: p.season, number: p.number, stream: p.url, plot: None, aired: p.aired, duration: None, thumbnail: None, available_until: None, protected: false })
            .collect())
    }
}

/// The stream's address is its context: `license` finds the entry, and its license server, by it.
fn widevine(url: &str) -> Drm {
    let manifest = if url.split(['?', '#']).next().is_some_and(|path| path.ends_with(".mpd")) { Manifest::Dash } else { Manifest::Hls };
    Drm { key_system: KeySystem::Widevine, manifest, certificate: None, pssh: None, context: url.into() }
}

fn relay(config: &Config) -> Result<Option<Relay>, Error> {
    Ok(browser(config)?.map(|b| Relay { browser: Some(b), filter: false }))
}

fn list(config: &Config) -> Result<List, Error> {
    let url = setting(config, "url").ok_or_else(|| Error::Setting("url".into()))?;
    let mut headers = vec![("accept".to_string(), "application/json".to_string())];
    if let Some(token) = setting(config, "token") {
        headers.push(("authorization".into(), format!("Bearer {token}")));
    }
    let key = format!("list:{:016x}", fnv1a(url.as_bytes()));
    let kept: Option<Kept> = storage::get(&key).and_then(|v| serde_json::from_str(&v).ok());
    if let Some(kept) = &kept {
        headers.push(("if-none-match".into(), kept.etag.clone()));
    }
    let response = send(&Request { method: "GET".into(), url: url.into(), headers, body: None, browser: browser(config)? })?;
    let body = match (response.status, kept) {
        (304, Some(kept)) => kept.body,
        (200..=299, _) => {
            let body = String::from_utf8(response.body).map_err(|e| Error::BadResponse(e.to_string()))?;
            match response.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("etag")) {
                Some((_, etag)) => {
                    let kept = serde_json::to_string(&Kept { etag: etag.clone(), body: body.clone() }).expect("strings serialize");
                    if let Err(e) = storage::set(&key, &kept, None, true) {
                        log(Level::Warn, &format!("list not kept: {e}"));
                    }
                }
                None => storage::delete(&key),
            }
            body
        }
        (401 | 403, _) => return Err(Error::AuthFailed),
        (status, _) => return Err(Error::Http(status)),
    };
    serde_json::from_str(&body).map_err(|e| Error::BadResponse(e.to_string()))
}

#[cfg(feature = "optional")]
impl nightglass_plugin::filter::Guest for JsonList {
    fn filter(_config: Config, _url: String, media: nightglass_plugin::types::Media) -> Result<nightglass_plugin::types::Media, Error> {
        Ok(media)
    }
}

#[cfg(feature = "optional")]
impl nightglass_plugin::license::Guest for JsonList {
    fn license(config: Config, request: nightglass_plugin::types::LicenseRequest) -> Result<Vec<u8>, Error> {
        let list = list(&config)?;
        let channels = list.channels.into_iter().filter(|e| e.protected).map(|e| (e.url, e.license));
        let movies = list.movies.into_iter().filter(|m| m.protected).map(|m| (m.url, m.license));
        let server = channels.chain(movies).find(|(url, _)| *url == request.context).and_then(|(_, license)| license);
        let server = server.ok_or_else(|| Error::BadResponse(format!("no license server for {}", request.context)))?;
        let headers = vec![("content-type".to_string(), "application/octet-stream".to_string())];
        let response = send(&Request { method: "POST".into(), url: server, headers, body: Some(request.challenge), browser: browser(&config)? })?;
        match response.status {
            200..=299 => Ok(response.body),
            status => Err(Error::Http(status)),
        }
    }
}

#[cfg(feature = "optional")]
impl nightglass_plugin::sharing::Guest for JsonList {
    fn shareable(config: Config, channel: Channel) -> bool {
        list(&config).is_ok_and(|list| list.channels.iter().any(|e| e.url == channel.stream && !e.private))
    }
}

#[cfg(feature = "optional")]
impl nightglass_plugin::progressive::Guest for JsonList {
    fn load_live(config: Config) -> Result<(Catalog, Vec<String>), Error> {
        let Some(url) = setting(&config, "live").filter(|url| !url.is_empty()) else {
            return Ok((Self::load_catalog(config)?, Vec::new()));
        };
        let mut preview = vec![("url".into(), url.to_owned())];
        preview.extend(config.into_iter().filter(|(k, _)| k == "browser" || k == "pending"));
        let mut live = Self::load_catalog(preview)?;
        live.movies.clear();
        live.series.clear();
        Ok((live, vec!["JSON list".into()]))
    }

    fn load_batch(config: Config, index: u32) -> Result<(Vec<Movie>, Vec<Series>), Error> {
        if index != 0 {
            return Err(Error::BadResponse("unknown batch".into()));
        }
        let catalog = Self::load_catalog(config)?;
        Ok((catalog.movies, catalog.series))
    }
}

#[cfg(feature = "optional")]
export!(JsonList, filter, license, sharing, progressive);
#[cfg(not(feature = "optional"))]
export!(JsonList);
