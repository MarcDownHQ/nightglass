//! Streams the app fetches on the player's behalf, served on 127.0.0.1: for servers the player can't talk to
//! itself (a browser handshake), or whose answers need changing before it can read them (`Provider::filter`).
//! HLS playlists are rewritten so that every playlist, segment and key they name comes back through here.

use std::collections::{BTreeMap, HashMap};
use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Full, Limited, StreamBody};
use hyper::body::Frame;
use hyper::header::{HeaderValue, CONTENT_LENGTH, CONTENT_TYPE, RANGE};
use hyper::{Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio::sync::OnceCell;
use url::Url;
use uuid::Uuid;

use crate::{Config, Http, IptvError, LicenseKind, LicenseRequest, Media, Playback, Provider, Relay, Request, Result, Track};

mod dash;
pub mod decoded;
mod hls;
mod matroska;
mod mpegts;
mod pool;
mod progressive;
mod repair;
mod pull;
mod pull_hls;
mod protected;
mod restream;
#[cfg(test)]
mod test_support;

use mpegts::first_pts;
use progressive::Progressive;
pub use pool::{Held, Pool, Sharing, poolable};
pub use protected::widevine_helper;
pub use repair::Repair;
pub use restream::Restream;

/// A session nobody asked anything of for this long is forgotten.
const IDLE: Duration = Duration::from_secs(6 * 3600);
/// A protected session holds a CDM helper: once nobody asks anything of it for this long, the next session opened
/// lets it go.
const PROTECTED_IDLE: Duration = Duration::from_secs(120);
/// A shared view nobody fetched from for this long is no longer played: the next sweep empties its pool.
const POOL_IDLE: Duration = Duration::from_secs(60);
const SWEEP_EVERY: Duration = if cfg!(test) { Duration::from_millis(50) } else { POOL_IDLE };

/// iOS may take back the listening socket of an app it suspends: every accept fails from then on. Elsewhere a failing
/// accept is only retried.
const LISTENER_RECLAIMED: bool = cfg!(any(target_os = "ios", test));
/// Failed accepts in a row, 100 ms apart, before the listener counts as lost.
const LOST_AFTER: u32 = 5;

/// Passed on from the upstream answer when the body is passed on as is.
const PASSED_ON: [&str; 5] = ["content-type", "content-length", "content-range", "accept-ranges", "cache-control"];

type Body = UnsyncBoxBody<Bytes, std::io::Error>;

/// Started with the first relayed playback; one per app. Cheap to clone.
#[derive(Clone)]
pub struct RelayServer(Arc<Inner>);

struct Inner {
    http: Http,
    port: OnceCell<u16>,
    /// What each token serves.
    served: Mutex<HashMap<String, Served>>,
    /// Shared views keep their segments only while a sync session needs them.
    keeping: Arc<AtomicBool>,
    /// Where the segments of shared views that come too late are asked for, while people watch together.
    repair: Mutex<Option<Arc<dyn Repair>>>,
}

/// One segment or playlist a player asked a relayed session for, and where it comes from.
pub(super) struct Fetch<'a> {
    pub(super) upstream: Url,
    pub(super) port: u16,
    pub(super) token: &'a str,
    /// The segment's program date-time, to set the clock with.
    pub(super) date: Option<i64>,
}

/// What the relay serves under one token.
#[derive(Clone)]
enum Served {
    Relayed(Arc<Session>),
    Restreamed(Arc<restream::Feed>),
    License(Arc<License>),
}

/// Only the opaque challenge and response cross the loopback connection.
/// The plugin retains its credentials, playback context and license server address.
struct License {
    provider: Arc<dyn Provider>,
    config: Config,
    url: Url,
    context: String,
    used: Mutex<Instant>,
}

impl License {
    async fn answer(&self, request: hyper::Request<hyper::body::Incoming>) -> Response<Body> {
        if request.method() != hyper::Method::POST {
            return status(StatusCode::METHOD_NOT_ALLOWED);
        }
        let Ok(body) = Limited::new(request.into_body(), 1 << 20).collect().await else {
            return status(StatusCode::PAYLOAD_TOO_LARGE);
        };
        let challenge = body.to_bytes();
        if challenge.is_empty() {
            return status(StatusCode::BAD_REQUEST);
        }
        *lock(&self.used) = Instant::now();
        let request = LicenseRequest {
            kind: LicenseKind::Request,
            challenge: challenge.to_vec(),
            url: self.url.clone(),
            context: self.context.clone(),
        };
        match self.provider.license(&self.config, &request).await {
            Ok(bytes) if !bytes.is_empty() => {
                let mut response = Response::new(Full::new(Bytes::from(bytes)).map_err(|e| match e {}).boxed_unsync());
                response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
                response.headers_mut().insert(hyper::header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response
            }
            _ => status(StatusCode::BAD_GATEWAY),
        }
    }
}

struct Session {
    provider: Arc<dyn Provider>,
    config: Config,
    headers: Vec<(String, String)>,
    relay: Relay,
    urls: Mutex<Urls>,
    used: Mutex<Instant>,
    protected: Option<protected::Protected>,
    /// The program date-time of the segments its playlists named, by number, in microseconds since the epoch.
    dates: Mutex<BTreeMap<usize, i64>>,
    clock: Mutex<StreamClock>,
    /// A shared view's: the segments it keeps for the people watching together.
    pooling: Option<pool::Pooling>,
}

/// The broadcaster's clock of one load of a relayed live stream: how far its `EXT-X-PROGRAM-DATE-TIME` is from the
/// stream's own time stamps, read off the first dated MPEG-TS segment the player fetched.
#[derive(Clone, Debug, Default)]
pub struct StreamClock(Arc<OnceLock<i64>>);

impl StreamClock {
    /// When the broadcaster showed the picture stamped `pts` seconds, in milliseconds since the epoch.
    pub fn wall_ms(&self, pts: f64) -> Option<i64> {
        Some(self.0.get()?.div_euclid(1000).saturating_add((pts * 1000.0).round() as i64))
    }

    /// The stamp, in seconds, of the picture the broadcaster showed at `ms`.
    pub fn pts(&self, ms: i64) -> Option<f64> {
        Some(ms.saturating_sub(self.0.get()?.div_euclid(1000)) as f64 / 1000.0)
    }
}

/// The number of the address a session was opened with.
const MAIN: usize = 0;

/// A live stream names new segments on every refresh: past this many addresses, those unused for `FORGOTTEN` go.
const KEPT: usize = 8192;
const FORGOTTEN: Duration = Duration::from_secs(600);

/// The upstream addresses a session has handed out, by number, and when each was last named or fetched.
struct Urls<K = Url> {
    next: usize,
    sweep_at: usize,
    by_number: HashMap<usize, (K, Instant)>,
    numbers: HashMap<K, usize>,
}

impl<K> Default for Urls<K> {
    fn default() -> Self {
        Urls { next: 0, sweep_at: 0, by_number: HashMap::new(), numbers: HashMap::new() }
    }
}

#[derive(Default)]
pub struct Retirement(Vec<Weak<Session>>);

impl Retirement {
    pub fn drained(&self) -> bool {
        self.0.iter().all(|session| session.strong_count() == 0)
    }

    pub async fn wait(&self) -> bool {
        for _ in 0..100 {
            if self.drained() { return true; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.drained()
    }
}

impl RelayServer {
    pub fn new(http: Http) -> Self {
        RelayServer(Arc::new(Inner { http, port: OnceCell::new(), served: Mutex::default(), keeping: Arc::default(), repair: Mutex::default() }))
    }

    /// While people watch together: a shared view's segment that fails or comes too late for the player is asked of
    /// `repair` too, and the first whole answer is served. None fetches each from its server alone.
    pub fn repair(&self, repair: Option<Arc<dyn Repair>>) {
        *lock(&self.0.repair) = repair;
    }

    /// `playback` with its stream and each of its tracks on 127.0.0.1. `Sharing::Allowed` on a `poolable` playback:
    /// its last minute is kept in a pool (`pool`).
    pub async fn relay(&self, provider: Arc<dyn Provider>, config: Config, playback: Playback, sharing: Sharing) -> Result<Playback> {
        let pooling = (sharing == Sharing::Allowed && poolable(&playback)).then(pool::Pooling::default);
        let mut tracks = Vec::with_capacity(playback.tracks.len());
        for track in &playback.tracks {
            let alone = Playback { url: track.url.clone(), tracks: Vec::new(), ..playback.clone() };
            tracks.push(Track { url: self.open(provider.clone(), config.clone(), alone, None).await?, ..track.clone() });
        }
        let url = self.open(provider, config, Playback { tracks: Vec::new(), ..playback }, pooling).await?;
        Ok(Playback { tracks, ..url.into() })
    }

    /// The address the player opens for `playback`, served by `provider` until it goes unused, its segments kept by
    /// `pooling` when given.
    async fn open(&self, provider: Arc<dyn Provider>, config: Config, playback: Playback, pooling: Option<pool::Pooling>) -> Result<Url> {
        let port = self.port().await?;
        let token = Uuid::new_v4().simple().to_string();
        let session = Arc::new(Session {
            provider,
            config,
            headers: playback.headers.into_iter().collect(),
            relay: playback.relay.unwrap_or_default(),
            urls: Mutex::default(),
            used: Mutex::new(Instant::now()),
            protected: None,
            dates: Mutex::default(),
            clock: Mutex::default(),
            pooling,
        });
        let local = session.local(port, &token, &playback.url);
        self.serve(token, Served::Relayed(session));
        Ok(local)
    }

    /// Android's MediaDrm acquires and renews licenses via the plugin that resolved this playback.
    pub async fn license_url(&self, provider: Arc<dyn Provider>, config: Config, url: Url, context: String) -> Result<Url> {
        let port = self.port().await?;
        let token = Uuid::new_v4().simple().to_string();
        let local = Url::parse(&format!("http://127.0.0.1:{port}/{token}/license")).expect("local license address");
        self.serve(token, Served::License(Arc::new(License { provider, config, url, context, used: Mutex::new(Instant::now()) })));
        Ok(local)
    }

    /// Whether shared views keep their segments: while off, their pools stay empty.
    pub fn keep_pools(&self, keeping: bool) {
        self.0.keeping.store(keeping, Ordering::SeqCst);
        if !keeping {
            for served in lock(&self.0.served).values() {
                if let Served::Relayed(session) = served
                    && let Some(pooling) = &session.pooling
                {
                    pooling.pool.clear();
                }
            }
        }
    }

    fn serve(&self, token: String, served: Served) {
        let mut all = lock(&self.0.served);
        forget_idle(&mut all);
        all.insert(token, served);
    }

    /// The token the relay serves `player`, an address `open` gave, under.
    pub fn token_of<'a>(&self, player: &'a str) -> Option<&'a str> {
        let prefix = format!("http://{}/", SocketAddr::from((Ipv4Addr::LOCALHOST, *self.0.port.get()?)));
        player.split_once(&prefix)?.1.split('/').next()
    }

    /// The address the provider is asked for when a player opens `player`: its own, or that of the stream relayed there.
    pub fn origin(&self, player: &str) -> Option<Url> {
        match self.token_of(player) {
            None => Url::parse(player).ok(),
            Some(token) => match self.served(token)? {
                Served::Relayed(session) => lock(&session.urls).by_number.get(&MAIN).map(|(url, _)| url.clone()),
                _ => None,
            },
        }
    }

    /// Retire the local URL and wait for in-flight playlist and segment requests
    /// before another device is allowed to open the provider stream.
    pub async fn retire(&self, player: &str) -> bool {
        self.revoke(player).wait().await
    }

    /// Keep a receipt so a later handoff can check requests that outlived the first wait.
    pub fn revoke(&self, player: &str) -> Retirement {
        let Some(port) = self.0.port.get() else { return Retirement::default() };
        let prefix = format!("http://127.0.0.1:{port}/");
        // An mpv EDL can contain several separately registered audio and video URLs.
        let mut served = lock(&self.0.served);
        Retirement(player.split(&prefix).skip(1).filter_map(|part| {
            match served.remove(part.split_once('/')?.0)? {
                Served::Relayed(session) => Some(Arc::downgrade(&session)),
                _ => None,
            }
        }).collect())
    }

    fn served(&self, token: &str) -> Option<Served> {
        lock(&self.0.served).get(token).cloned()
    }

    /// Starts a new load of the stream at `player`, an address `open` gave, alone or in an EDL: the clock that comes
    /// back is set by the first dated segment the player fetches from now on. None for a stream the relay does not
    /// serve as is.
    pub fn new_load(&self, player: &str) -> Option<StreamClock> {
        match self.served(self.token_of(player)?)? {
            Served::Restreamed(feed) => Some(feed.new_load()),
            Served::Relayed(session) if session.protected.is_none() => {
                let clock = StreamClock::default();
                *lock(&session.clock) = clock.clone();
                Some(clock)
            }
            Served::Relayed(_) | Served::License(_) => None,
        }
    }

    /// The pool of the shared view at `player`, an address `relay` gave with `Sharing::Allowed`, while shared views keep
    /// their segments. None for any other.
    pub fn pool(&self, player: &str) -> Option<Arc<Pool>> {
        if !self.0.keeping.load(Ordering::SeqCst) {
            return None;
        }
        let Served::Relayed(session) = self.served(self.token_of(player)?)? else { return None };
        session.pooling.as_ref().map(|p| p.pool.clone())
    }

    async fn port(&self) -> Result<u16> {
        Ok(*self.0.port.get_or_try_init(|| self.listen()).await?)
    }

    async fn listen(&self) -> Result<u16> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.map_err(|e| IptvError::Network(format!("relay: {e}")))?;
        let port = listener.local_addr().map_err(|e| IptvError::Network(format!("relay: {e}")))?.port();
        let inner = Arc::downgrade(&self.0);
        let swept = inner.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(SWEEP_EVERY).await;
                let Some(inner) = swept.upgrade() else { return };
                forget_idle(&mut lock(&inner.served));
            }
        });
        tokio::spawn(accept(listener, port, inner));
        Ok(port)
    }

    async fn answer(&self, request: hyper::Request<hyper::body::Incoming>, port: u16) -> Response<Body> {
        let mut parts = request.uri().path().trim_start_matches('/').splitn(2, '/');
        let (token, name) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        let session = match self.served(token) {
            Some(Served::Relayed(session)) => session,
            Some(Served::Restreamed(feed)) => return feed.answer(name).await,
            Some(Served::License(license)) if name == "license" => return license.answer(request).await,
            Some(Served::License(_)) | None => return status(StatusCode::NOT_FOUND),
        };
        // A streamed HTTP response can outlive the handler. Keep its session
        // until the player drains or drops the body, including protected streams.
        let response = self.answer_session(&session, request.headers(), request.uri(), port, token, name).await;
        response.map(|body| body.map_frame(move |frame| {
            let _guard = &session;
            frame
        }).boxed_unsync())
    }

    async fn answer_session(&self, session: &Arc<Session>, headers: &hyper::HeaderMap, uri: &hyper::Uri, port: u16, token: &str, name: &str) -> Response<Body> {
        let range = headers.get(RANGE).and_then(|v| v.to_str().ok()).map(str::to_string);
        if let Some(protected) = &session.protected {
            *lock(&session.used) = Instant::now();
            return protected::answer(&self.0.http, session, protected, name, uri.query(), range, port, token).await;
        }
        let number = name.split('.').next().and_then(|n| n.parse::<usize>().ok());
        let Some((number, upstream)) = number.and_then(|n| Some((n, lock(&session.urls).get(n)?))) else { return status(StatusCode::NOT_FOUND) };
        *lock(&session.used) = Instant::now();
        let date = lock(&session.dates).get(&number).copied().filter(|_| from_start(range.as_deref()) && lock(&session.clock).0.get().is_none());
        let keeping = self.0.keeping.load(Ordering::SeqCst);
        let pooled = session.pooled(number, range.as_deref()).filter(|pooled| keeping || matches!(pooled, Pooled::Progressive(_)));
        let fetch = Fetch { upstream, port, token, date };
        let repair = lock(&self.0.repair).clone();
        if let (Some(Pooled::Segment(pool, held)), Some(repair)) = (&pooled, &repair) {
            return repair::repaired(&self.0.http, session, &fetch, (pool.clone(), *held), repair.clone()).await;
        }
        match session.relay_one(&self.0.http, &fetch, range).await {
            Ok(response) => match pooled {
                Some(Pooled::Segment(pool, held)) if response.status() == StatusCode::OK => keep(response, pool, held),
                Some(Pooled::Progressive(pool)) => Progressive::new(&self.0.http, session, &fetch, pool, repair, &self.0.keeping).serve(response),
                _ => response,
            },
            Err(e) => {
                log::warn!("relay: {e}");
                status(StatusCode::BAD_GATEWAY)
            }
        }
    }
}

/// What a shared view's pool keeps of an answer.
enum Pooled {
    /// A segment its playlists named.
    Segment(Arc<Pool>, Held),
    /// Its main address read from the start, should it be a progressive stream.
    Progressive(Arc<Pool>),
}

impl Session {
    fn pooled(&self, number: usize, range: Option<&str>) -> Option<Pooled> {
        let pooling = self.pooling.as_ref()?;
        if range.is_none()
            && let Some(held) = pooling.held(number)
        {
            return Some(Pooled::Segment(pooling.pool.clone(), held));
        }
        (number == MAIN && from_start(range)).then(|| Pooled::Progressive(pooling.pool.clone()))
    }

    async fn relay_one(&self, http: &Http, fetch: &Fetch<'_>, range: Option<String>) -> Result<Response<Body>> {
        let &Fetch { ref upstream, port, token, date } = fetch;
        let mut answer = self.open_upstream(http, upstream, range.filter(|_| !self.relay.filter)).await?;
        let content_type = answer.header("content-type").map(str::to_string);
        if !(200..300).contains(&answer.status) {
            return Ok(passed_on(answer, None));
        }
        let mut first = None;
        if !self.relay.filter && !is_playlist(&answer.url, content_type.as_deref()) {
            first = answer.chunk().await?;
            if date.is_some() {
                let mut head = first.map(Vec::from).unwrap_or_default();
                while head.len() < STAMP_WITHIN
                    && first_pts(&head).is_none()
                    && let Some(chunk) = answer.chunk().await?
                {
                    head.extend_from_slice(&chunk);
                }
                self.set_clock(date, &head);
                first = (!head.is_empty()).then(|| Bytes::from(head));
            }
            if !first.as_deref().is_some_and(starts_playlist) {
                return Ok(passed_on(answer, first));
            }
        }
        let mut body = first.map(Vec::from).unwrap_or_default();
        while let Some(chunk) = answer.chunk().await? {
            if body.len() + chunk.len() > Http::SEND_LIMIT {
                return Err(IptvError::Network(format!("{upstream}: larger than {} MB", Http::SEND_LIMIT >> 20)));
            }
            body.extend_from_slice(&chunk);
        }
        let mut media = Media { content_type, body };
        if self.relay.filter {
            media = self.provider.filter(&self.config, &answer.url, media).await?;
        }
        if is_playlist(&answer.url, media.content_type.as_deref()) || starts_playlist(&media.body) {
            let text = String::from_utf8_lossy(&media.body);
            media = Media { content_type: Some("application/vnd.apple.mpegurl".into()), body: self.rewrite(text.trim_start_matches('\u{feff}'), &answer.url, port, token).into_bytes() };
        } else {
            self.set_clock(date, &media.body);
        }
        let mut response = Response::new(Full::new(Bytes::from(media.body)).map_err(|e| match e {}).boxed_unsync());
        if let Some(value) = media.content_type.and_then(|ct| HeaderValue::from_str(&ct).ok()) {
            response.headers_mut().insert(CONTENT_TYPE, value);
        }
        Ok(response)
    }

    /// `upstream` with the stream's headers and handshake, asked once more when refused or busy.
    async fn open_upstream(&self, http: &Http, upstream: &Url, range: Option<String>) -> Result<crate::Opened> {
        let mut headers = self.headers.clone();
        if let Some(range) = range {
            headers.push(("Range".into(), range));
        }
        let request = Request { headers, browser: self.relay.browser, ..Request::get(upstream.clone()) };
        let answer = http.open(request.clone()).await?;
        if matches!(answer.status, 403 | 502 | 503) {
            return http.open(request).await;
        }
        Ok(answer)
    }

    /// Every address the playlist names, made to come back through the relay.
    fn rewrite(&self, playlist: &str, base: &Url, port: u16, token: &str) -> String {
        let listing = playlist.contains("#EXT-X-PROGRAM-DATE-TIME:").then(|| pull_hls::listing(playlist, base));
        let mut dates: HashMap<&Url, i64> = HashMap::new();
        // Byte ranges of one file share its address: only the first starts the file, where the clock is read.
        for (url, date) in listing.as_ref().map(|l| pull_hls::dates(l)).unwrap_or_default() {
            dates.entry(url).or_insert(date);
        }
        if let Some(pooling) = &self.pooling {
            pooling.master(playlist);
        }
        if let (Some(pooling), Some(listing)) = (&self.pooling, &listing) {
            pooling.list(listing, playlist, &dates, KEPT, |url| lock(&self.urls).number(url));
        }
        let mut out = String::with_capacity(playlist.len() * 2);
        for line in playlist.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') {
                out.push_str(&self.rewrite_attributes(line, base, port, token));
            } else if line.trim().is_empty() {
                out.push_str(line);
            } else {
                match base.join(line.trim()) {
                    Ok(url) => {
                        if let Some(&date) = dates.get(&url) {
                            self.date(lock(&self.urls).number(&url), date);
                        }
                        out.push_str(self.local(port, token, &url).as_str())
                    }
                    Err(_) => out.push_str(line),
                }
            }
            out.push('\n');
        }
        out
    }

    /// `URI="…"` in a tag (`EXT-X-KEY`, `EXT-X-MAP`, `EXT-X-MEDIA`…).
    fn rewrite_attributes(&self, line: &str, base: &Url, port: u16, token: &str) -> String {
        const MARK: &str = "URI=\"";
        let mut out = String::new();
        let mut rest = line;
        while let Some(start) = rest.find(MARK) {
            let (before, after) = rest.split_at(start + MARK.len());
            out.push_str(before);
            let Some(end) = after.find('"') else {
                rest = after;
                break;
            };
            match base.join(&after[..end]) {
                Ok(url) if matches!(url.scheme(), "http" | "https") => out.push_str(self.local(port, token, &url).as_str()),
                _ => out.push_str(&after[..end]),
            }
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    }

    fn set_clock(&self, date: Option<i64>, segment: &[u8]) {
        if let Some((date, pts)) = date.zip(first_pts(segment)) {
            let _ = lock(&self.clock).0.set(date - pts);
        }
    }

    fn date(&self, number: usize, date: i64) {
        let mut dates = lock(&self.dates);
        dates.insert(number, date);
        while dates.len() > KEPT {
            dates.pop_first();
        }
    }

    /// The relay's address for `url`, numbered in this session. The extension stays: players guess formats from it.
    fn local(&self, port: u16, token: &str, url: &Url) -> Url {
        let number = lock(&self.urls).number(url);
        let extension = url
            .path_segments()
            .and_then(|mut s| s.next_back())
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, ext)| ext)
            .filter(|ext| (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()));
        let name = extension.map_or(number.to_string(), |ext| format!("{number}.{ext}"));
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        Url::parse(&format!("http://{address}/{token}/{name}")).expect("relay address")
    }
}

impl<K: Clone + Eq + std::hash::Hash> Urls<K> {
    fn number(&mut self, url: &K) -> usize {
        if let Some(&n) = self.numbers.get(url) {
            self.get(n);
            return n;
        }
        if self.by_number.len() >= self.sweep_at.max(KEPT) {
            self.by_number.retain(|_, (_, used)| used.elapsed() < FORGOTTEN);
            let kept = &self.by_number;
            self.numbers.retain(|_, n| kept.contains_key(n));
            self.sweep_at = self.by_number.len() * 2;
        }
        let n = self.next;
        self.next += 1;
        self.by_number.insert(n, (url.clone(), Instant::now()));
        self.numbers.insert(url.clone(), n);
        n
    }

    fn get(&mut self, number: usize) -> Option<K> {
        let (url, used) = self.by_number.get_mut(&number)?;
        *used = Instant::now();
        Some(url.clone())
    }
}

/// Serves the relay's port until the last of its handles goes. Once the listener is lost, the same port is bound
/// again: the addresses already given out keep working.
async fn accept(listener: TcpListener, port: u16, inner: Weak<Inner>) {
    let mut listener = Some(listener);
    let mut failures = 0;
    loop {
        let accepted = match &listener {
            Some(listener) => listener.accept().await,
            None => match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
                Ok(bound) => {
                    listener = Some(bound);
                    continue;
                }
                Err(e) => Err(e),
            },
        };
        let Some(inner) = inner.upgrade() else { return };
        let stream = match accepted {
            Ok((stream, _)) => stream,
            Err(e) => {
                log::warn!("relay: {e}");
                drop(inner);
                failures += 1;
                if LISTENER_RECLAIMED && failures >= LOST_AFTER {
                    // Closed first: it may still hold the port.
                    listener = None;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        failures = 0;
        let server = RelayServer(inner);
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |request| {
                let server = server.clone();
                async move { Ok::<_, Infallible>(server.answer(request, port).await) }
            });
            let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
        });
    }
}

/// `response` as it comes, its body kept in `pool` once whole: at its end, or once its announced length came, past
/// which the server does not wait for the end. A body that fails on the way is not kept.
fn keep(response: Response<Body>, pool: Arc<Pool>, held: Held) -> Response<Body> {
    let (parts, body) = response.into_parts();
    let length = parts.headers.get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<usize>().ok());
    let frames = futures_util::stream::unfold(Some((body, pool::Collector::new(length))), move |state| {
        let pool = pool.clone();
        async move {
            let (mut body, mut collector) = state?;
            match body.frame().await {
                Some(Ok(frame)) => {
                    if let Some(whole) = frame.data_ref().and_then(|data| collector.push(data)) {
                        pool.keep(held, whole);
                    }
                    Some((Ok(frame), Some((body, collector))))
                }
                Some(Err(e)) => Some((Err(e), None)),
                None => {
                    if let Some(whole) = collector.finish() {
                        pool.keep(held, whole);
                    }
                    None
                }
            }
        }
    });
    Response::from_parts(parts, BodyExt::boxed_unsync(StreamBody::new(frames)))
}

fn from_start(range: Option<&str>) -> bool {
    range.is_none_or(|r| r.trim().strip_prefix("bytes=").is_some_and(|r| r.trim_start().starts_with("0-")))
}

/// How far into a segment its first time stamp is looked for.
const STAMP_WITHIN: usize = 16 * 1024;

/// A playlist served under a name or a type that does not say so.
fn starts_playlist(body: &[u8]) -> bool {
    body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body).starts_with(b"#EXTM3U")
}

fn is_playlist(url: &Url, content_type: Option<&str>) -> bool {
    let path = url.path().to_ascii_lowercase();
    content_type.is_some_and(|ct| ct.to_ascii_lowercase().contains("mpegurl")) || path.ends_with(".m3u8") || path.ends_with(".m3u")
}

/// The upstream answer as it comes: status, the headers a player needs, and the body as it arrives.
fn passed_on(answer: crate::Opened, first: Option<Bytes>) -> Response<Body> {
    let mut response = Response::builder().status(answer.status);
    for (name, value) in &answer.headers {
        if PASSED_ON.contains(&name.to_ascii_lowercase().as_str()) {
            response = response.header(name, value);
        }
    }
    let first = futures_util::stream::iter(first.map(|chunk| Ok(Frame::data(chunk))));
    let rest = futures_util::stream::unfold(Some(answer.into_body()), |body| async move {
        let mut body = body?;
        match body.chunk().await {
            Ok(Some(chunk)) => Some((Ok(Frame::data(chunk)), Some(body))),
            Ok(None) => None,
            Err(e) => Some((Err(std::io::Error::other(e.to_string())), None)),
        }
    });
    let chunks = futures_util::StreamExt::chain(first, rest);
    response.body(BodyExt::boxed_unsync(StreamBody::new(chunks))).unwrap_or_else(|_| status(StatusCode::BAD_GATEWAY))
}

fn status(code: StatusCode) -> Response<Body> {
    let mut response = Response::new(Full::new(Bytes::new()).map_err(|e| match e {}).boxed_unsync());
    *response.status_mut() = code;
    response.headers_mut().insert(CONTENT_LENGTH, HeaderValue::from_static("0"));
    response
}

fn forget_idle(served: &mut HashMap<String, Served>) {
    served.retain(|_, served| match served {
        Served::Relayed(s) => {
            let idle = lock(&s.used).elapsed();
            if let Some(pooling) = s.pooling.as_ref().filter(|_| idle >= POOL_IDLE) {
                pooling.pool.clear();
            }
            idle < if s.protected.is_some() { PROTECTED_IDLE } else { IDLE }
        }
        Served::License(l) => lock(&l.used).elapsed() < IDLE,
        Served::Restreamed(_) => true,
    });
}

/// `m`, still usable after a thread panicked holding it.
pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::{BoxFuture, Catalog, ProviderInfo};

    /// Upper-cases segments, leaves the rest.
    struct Shouting(ProviderInfo);

    impl Provider for Shouting {
        fn info(&self) -> &ProviderInfo {
            &self.0
        }
        fn catalog<'a>(&'a self, _config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
            Box::pin(async { Ok(Catalog::default()) })
        }
        fn filter<'a>(&'a self, _config: &'a Config, url: &'a Url, media: Media) -> BoxFuture<'a, Result<Media>> {
            Box::pin(async move {
                if !url.path().ends_with(".ts") {
                    return Ok(media);
                }
                Ok(Media { content_type: Some("video/mp2t".into()), body: media.body.to_ascii_uppercase() })
            })
        }
    }

    pub(super) fn provider() -> Arc<dyn Provider> {
        Arc::new(Shouting(ProviderInfo { id: "s".into(), name: "S".into(), fields: Vec::new(), resolves_streams: true, presets: Vec::new() }))
    }

    /// The relay stops with the last of its handles: keep the first one.
    pub(super) async fn open(server: &MockServer, path: &str, relay: Relay) -> (RelayServer, Url) {
        let relay_server = RelayServer::new(Http::new());
        let playback = Playback { url: Url::parse(&format!("{}{path}", server.uri())).unwrap(), headers: [("X-Key".into(), "k".into())].into(), relay: Some(relay), tracks: Vec::new(), chapters: Vec::new(), drm: None };
        let local = relay_server.open(provider(), Config::new(), playback, None).await.unwrap();
        (relay_server, local)
    }

    pub(super) async fn get(url: &str, range: Option<&str>) -> (u16, Option<String>, String) {
        let mut request = reqwest::Client::new().get(url);
        if let Some(range) = range {
            request = request.header("Range", range);
        }
        let r = request.send().await.unwrap();
        let ct = r.headers().get("content-type").map(|v| v.to_str().unwrap().to_string());
        (r.status().as_u16(), ct, r.text().await.unwrap())
    }

    pub(super) fn addresses(playlist: &str) -> Vec<String> {
        playlist.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(str::to_string).collect()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_lost_listener_is_bound_again_on_the_same_port() {
        let server = MockServer::start().await;
        Mock::given(path("/live/1.ts")).respond_with(ResponseTemplate::new(200).set_body_raw("segment", "video/mp2t")).mount(&server).await;
        // The accepted end of a closed connection keeps the port and fails every accept, as a reclaimed listener does.
        let first = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = first.local_addr().unwrap();
        let peer = std::net::TcpStream::connect(address).unwrap();
        let (dead, _) = first.accept().unwrap();
        drop((first, peer));
        dead.set_nonblocking(true).unwrap();
        let dead = TcpListener::from_std(std::os::fd::OwnedFd::from(dead).into()).unwrap();
        assert!(dead.accept().await.is_err());

        let relay = RelayServer::new(Http::new());
        relay.0.port.set(address.port()).unwrap();
        tokio::spawn(accept(dead, address.port(), Arc::downgrade(&relay.0)));
        let playback = Playback { url: Url::parse(&format!("{}/live/1.ts", server.uri())).unwrap(), headers: Default::default(), relay: Some(Relay::default()), tracks: Vec::new(), chapters: Vec::new(), drm: None };
        let local = relay.open(provider(), Config::new(), playback, None).await.unwrap();
        assert_eq!(local.port(), Some(address.port()));
        for _ in 0..50 {
            if reqwest::get(local.as_str()).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(get(local.as_str(), None).await.0, 200);
    }

    #[tokio::test]
    async fn handoff_revokes_relay_and_waits_for_outstanding_requests() {
        let server = MockServer::start().await;
        let (relay, local) = open(&server, "/live/index.m3u8", Relay::default()).await;
        let token = relay.token_of(local.as_str()).unwrap();
        let held = relay.served(token).unwrap();
        let retire = relay.retire(local.as_str());
        tokio::pin!(retire);
        assert!(tokio::time::timeout(Duration::from_millis(20), &mut retire).await.is_err());
        assert!(relay.served(token).is_none());
        drop(held);
        assert!(retire.await);
        assert!(relay.retire("https://example.test/direct").await);
    }

    #[tokio::test]
    async fn relays_an_hls_stream() {
        let server = MockServer::start().await;
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\ntracks/mono.m3u8\n";
        let media = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x1\n#EXTINF:5,\n/seg/a.ts?t=1\n#EXTINF:5,\nb.ts\n";
        Mock::given(path("/live/index.m3u8")).and(header("x-key", "k")).respond_with(ResponseTemplate::new(200).set_body_raw(master, "text/plain")).mount(&server).await;
        Mock::given(path("/live/tracks/mono.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(media, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/seg/a.ts")).respond_with(ResponseTemplate::new(200).set_body_raw("a-bytes", "image/webp")).mount(&server).await;
        Mock::given(path("/live/tracks/key.bin")).respond_with(ResponseTemplate::new(200).set_body_string("key")).mount(&server).await;

        let (_relay, local) = open(&server, "/live/index.m3u8", Relay { browser: None, filter: true }).await;
        assert_eq!(local.host_str(), Some("127.0.0.1"));
        assert!(local.path().ends_with("/0.m3u8"));
        let (status, ct, body) = get(local.as_str(), None).await;
        assert_eq!((status, ct.as_deref()), (200, Some("application/vnd.apple.mpegurl")));
        let tracks = &addresses(&body)[0];
        assert!(tracks.starts_with(&format!("http://127.0.0.1:{}/", local.port().unwrap())) && tracks.ends_with("/1.m3u8"), "{body}");

        let (_, _, body) = get(tracks, None).await;
        let key = body.lines().find(|l| l.starts_with("#EXT-X-KEY")).unwrap();
        assert!(key.starts_with("#EXT-X-KEY:METHOD=AES-128,URI=\"http://127.0.0.1:") && key.ends_with("/2.bin\",IV=0x1"), "{key}");
        let segments = addresses(&body);
        assert!(segments[0].ends_with("/3.ts") && segments[1].ends_with("/4.ts"), "{body}");

        assert_eq!(get(&segments[0], None).await, (200, Some("video/mp2t".into()), "A-BYTES".into()));
        let key_url = &key[key.find("http").unwrap()..key.find("\",IV").unwrap()];
        assert_eq!(get(key_url, None).await.2, "key");
        assert_eq!(get(&segments[1], None).await.0, 404, "upstream 404 is passed on");
    }

    #[tokio::test]
    async fn a_refused_answer_is_asked_once_more() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(403)).up_to_n_times(1).with_priority(1).mount(&server).await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw("#EXTM3U\n#EXTINF:5,\na.ts\n", "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/busy.m3u8")).respond_with(ResponseTemplate::new(503)).up_to_n_times(1).with_priority(1).mount(&server).await;
        Mock::given(path("/live/busy.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw("#EXTM3U\n#EXTINF:5,\na.ts\n", "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/gone.m3u8")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&server).await;
        Mock::given(path("/live/broken.m3u8")).respond_with(ResponseTemplate::new(500)).expect(1).mount(&server).await;

        let (_relay, local) = open(&server, "/live/index.m3u8", Relay { browser: None, filter: false }).await;
        assert_eq!(get(local.as_str(), None).await.0, 200);
        let (_relay, local) = open(&server, "/live/busy.m3u8", Relay { browser: None, filter: false }).await;
        assert_eq!(get(local.as_str(), None).await.0, 200);
        let (_relay, local) = open(&server, "/live/gone.m3u8", Relay { browser: None, filter: false }).await;
        assert_eq!(get(local.as_str(), None).await.0, 404, "only a refusal or a busy server is asked again");
        let (_relay, local) = open(&server, "/live/broken.m3u8", Relay { browser: None, filter: false }).await;
        assert_eq!(get(local.as_str(), None).await.0, 500);
    }

    #[tokio::test]
    async fn playlists_resolve_against_where_redirects_lead() {
        let server = MockServer::start().await;
        Mock::given(path("/a/index.m3u8")).respond_with(ResponseTemplate::new(302).insert_header("location", "/b/index.m3u8")).mount(&server).await;
        Mock::given(path("/b/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string("#EXTM3U\nx.ts\n")).mount(&server).await;
        Mock::given(path("/b/x.ts")).respond_with(ResponseTemplate::new(200).set_body_string("bx")).mount(&server).await;
        let (_relay, local) = open(&server, "/a/index.m3u8", Relay::default()).await;
        let (_, _, body) = get(local.as_str(), None).await;
        assert_eq!(get(&addresses(&body)[0], None).await.2, "bx");
    }

    #[tokio::test]
    async fn other_answers_pass_on_as_they_come() {
        let server = MockServer::start().await;
        Mock::given(path("/film.mp4"))
            .and(header("range", "bytes=0-3"))
            .respond_with(ResponseTemplate::new(206).insert_header("content-range", "bytes 0-3/10").set_body_raw("film", "video/mp4"))
            .mount(&server)
            .await;
        let (_relay, local) = open(&server, "/film.mp4", Relay::default()).await;
        assert!(local.path().ends_with("/0.mp4"));
        let r = reqwest::Client::new().get(local).header("Range", "bytes=0-3").send().await.unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.headers()["content-range"], "bytes 0-3/10");
        assert_eq!(r.headers()["content-type"], "video/mp4");
        assert_eq!(r.text().await.unwrap(), "film");
    }

    #[tokio::test]
    async fn playlists_are_found_by_their_first_line() {
        let server = MockServer::start().await;
        let media = "\u{feff}#EXTM3U\n#EXTINF:5,\nseg-1.ts\n";
        Mock::given(path("/play.php")).respond_with(ResponseTemplate::new(200).set_body_raw(media, "application/octet-stream")).mount(&server).await;
        Mock::given(path("/seg-1.ts")).respond_with(ResponseTemplate::new(200).set_body_raw("ts", "video/mp2t")).mount(&server).await;
        let (_relay, local) = open(&server, "/play.php", Relay::default()).await;
        let (status, ct, body) = get(local.as_str(), None).await;
        assert_eq!((status, ct.as_deref()), (200, Some("application/vnd.apple.mpegurl")));
        let segment = &addresses(&body)[0];
        assert!(segment.ends_with("/1.ts"), "{body}");
        assert_eq!(get(segment, None).await.2, "ts");
    }

    #[tokio::test]
    async fn tracks_are_relayed_each_on_its_own_address() {
        let server = MockServer::start().await;
        for (name, body) in [("/video.mp4", "video"), ("/fr.m4a", "audio")] {
            Mock::given(path(name)).and(header("x-key", "k")).respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&server).await;
        }
        let relay_server = RelayServer::new(Http::new());
        let mut playback = Playback::from(Url::parse(&format!("{}/video.mp4", server.uri())).unwrap());
        playback.headers = [("X-Key".into(), "k".into())].into();
        playback.relay = Some(Relay::default());
        playback.tracks = vec![Track { url: Url::parse(&format!("{}/fr.m4a", server.uri())).unwrap(), language: Some("fr".into()), title: Some("Français".into()) }];
        let upstream = playback.url.clone();
        let relayed = relay_server.relay(provider(), Config::new(), playback, Sharing::Off).await.unwrap();
        assert_eq!(relay_server.origin(&relayed.player_url()), Some(upstream.clone()));
        assert_eq!(relay_server.origin(upstream.as_str()), Some(upstream));
        assert_eq!((relayed.relay, relayed.headers.len()), (None, 0));
        assert_eq!(get(relayed.url.as_str(), None).await.2, "video");
        let track = &relayed.tracks[0];
        assert_eq!((track.language.as_deref(), track.title.as_deref()), (Some("fr"), Some("Français")));
        assert_eq!(track.url.host_str(), Some("127.0.0.1"));
        assert_eq!(get(track.url.as_str(), None).await.2, "audio");
        assert!(relay_server.retire(&format!("edl://{};!new_stream;{}", relayed.url, track.url)).await);
        assert_eq!(get(track.url.as_str(), None).await.0, 404);
        assert_eq!(get(relayed.url.as_str(), None).await.0, 404);
    }

    #[tokio::test]
    async fn unknown_addresses_are_not_found() {
        let server = MockServer::start().await;
        let (_relay, local) = open(&server, "/x.m3u8", Relay::default()).await;
        let port = local.port().unwrap();
        assert_eq!(get(&format!("http://127.0.0.1:{port}/nope/0.m3u8"), None).await.0, 404);
        assert_eq!(get(local.join("7.ts").unwrap().as_str(), None).await.0, 404);
    }

    /// The start of an MPEG-TS segment: a PAT, then a video PES stamped `pts` (90 kHz) behind an adaptation field.
    pub(super) fn transport_stream(pts: u64) -> Vec<u8> {
        let mut pat = vec![0x47, 0x40, 0x00, 0x10, 0x00, 0x00, 0xb0, 0x0d];
        pat.resize(188, 0xff);
        let stamp = [0x21 | ((pts >> 29) & 0x0e) as u8, (pts >> 22) as u8, 0x01 | ((pts >> 14) & 0xfe) as u8, (pts >> 7) as u8, 0x01 | ((pts << 1) & 0xfe) as u8];
        let mut pes = vec![0x47, 0x41, 0x00, 0x30, 0x07, 0x50, 0, 0, 0, 0, 0, 0, 0x00, 0x00, 0x01, 0xe0, 0x00, 0x00, 0x80, 0x80, 0x05];
        pes.extend_from_slice(&stamp);
        pes.resize(188, 0xaa);
        [pat, pes].concat()
    }

    #[test]
    fn the_first_time_stamp_of_a_transport_stream() {
        assert_eq!(first_pts(&transport_stream(3_198_904_200)), Some(35_543_380_000));
        assert_eq!(first_pts(&transport_stream(0x1_ffff_fff7)), Some(0x1_ffff_fff7 * 100 / 9));
        assert_eq!(first_pts(&transport_stream(90_000)[..188]), None, "no PES in the first packets");
        assert_eq!(first_pts(b"#EXTM3U\n"), None);
    }

    #[test]
    fn only_a_segment_read_from_its_start_sets_the_clock() {
        assert!(from_start(None));
        assert!(from_start(Some("bytes=0-")));
        assert!(!from_start(Some("bytes=100-")));
    }

    #[tokio::test]
    async fn a_dated_live_stream_gets_the_broadcaster_s_clock() {
        let server = MockServer::start().await;
        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-PROGRAM-DATE-TIME:2026-12-08T20:00:00.000Z\n#EXTINF:5.005,\na.ts\n#EXTINF:5.005,\nb.ts\n";
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(media, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(3_198_904_200), "video/mp2t")).mount(&server).await;

        let (relay, local) = open(&server, "/live/index.m3u8", Relay::default()).await;
        let clock = relay.new_load(local.as_str()).unwrap();
        let (_, _, playlist) = get(local.as_str(), None).await;
        assert_eq!(clock.wall_ms(35_543.38), None, "no segment fetched yet");
        let (status, _, _) = get(&addresses(&playlist)[1], None).await;
        assert_eq!(status, 200);
        assert_eq!(clock.wall_ms(35_543.38), Some(1_796_760_005_005), "b.ts was shown 5.005 s after a.ts");
        assert_eq!(clock.wall_ms(35_553.38), Some(1_796_760_015_005));
        assert_eq!(clock.pts(1_796_760_015_005), Some(35_553.38));

        let edl = format!("edl://!no_clip;%{}%{local}", local.as_str().len());
        let next = relay.new_load(&edl).unwrap();
        assert_eq!(next.wall_ms(0.0), None, "a new load waits for its own first segment");
        get(&addresses(&playlist)[1], None).await;
        assert_eq!(next.wall_ms(35_543.38), Some(1_796_760_005_005));
        assert!(relay.new_load("http://cdn.test/live/index.m3u8").is_none());
    }

    #[tokio::test]
    async fn an_undated_stream_has_no_clock() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw("#EXTM3U\n#EXTINF:5,\na.ts\n", "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/a.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        let (relay, local) = open(&server, "/live/index.m3u8", Relay::default()).await;
        let clock = relay.new_load(local.as_str()).unwrap();
        let (_, _, playlist) = get(local.as_str(), None).await;
        get(&addresses(&playlist)[0], None).await;
        assert_eq!(clock.wall_ms(1.0), None);
    }

    #[test]
    fn byte_ranges_of_one_file_keep_the_date_of_its_start() {
        let session = Session {
            provider: provider(),
            config: Config::new(),
            headers: Vec::new(),
            relay: Relay::default(),
            urls: Mutex::default(),
            used: Mutex::new(Instant::now()),
            protected: None,
            dates: Mutex::default(),
            clock: Mutex::default(),
            pooling: None,
        };
        let playlist = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:01:00Z\n#EXTINF:6,\n#EXT-X-BYTERANGE:1000@0\nall.ts\n#EXTINF:6,\n#EXT-X-BYTERANGE:1000@1000\nall.ts\n";
        session.rewrite(playlist, &Url::parse("http://x.test/live/index.m3u8").unwrap(), 1, "t");
        assert_eq!(lock(&session.dates).values().copied().collect::<Vec<_>>(), [60_000_000]);
    }

    #[test]
    fn extensions_survive_only_when_plain() {
        let session = Session {
            provider: provider(),
            config: Config::new(),
            headers: Vec::new(),
            relay: Relay::default(),
            urls: Mutex::default(),
            used: Mutex::new(Instant::now()),
            protected: None,
            dates: Mutex::default(),
            clock: Mutex::default(),
            pooling: None,
        };
        let local = |s: &str| session.local(1, "t", &Url::parse(s).unwrap()).path().to_string();
        assert_eq!(local("http://x.test/a/seg.ts?x=1"), "/t/0.ts");
        assert_eq!(local("http://x.test/a/"), "/t/1");
        assert_eq!(local("http://x.test/a/b.weird-ext"), "/t/2");
        assert_eq!(local("http://x.test/a/seg.ts?x=1"), "/t/0.ts", "the same address keeps its number");
    }

    #[test]
    fn old_addresses_go_once_there_are_many() {
        let mut urls = Urls::default();
        let url = |i: usize| Url::parse(&format!("http://x.test/{i}.ts")).unwrap();
        for i in 0..KEPT {
            assert_eq!(urls.number(&url(i)), i);
        }
        let long_ago = Instant::now().checked_sub(FORGOTTEN * 2).unwrap();
        for (_, used) in urls.by_number.values_mut() {
            *used = long_ago;
        }
        assert_eq!(urls.get(7), Some(url(7)), "fetching an address keeps it");
        assert_eq!(urls.number(&url(KEPT)), KEPT);
        assert_eq!(urls.by_number.len(), 2);
        assert_eq!(urls.get(0), None);
        assert_eq!(urls.number(&url(7)), 7);
        assert_eq!(urls.number(&url(0)), KEPT + 1, "a forgotten address gets a new number");
    }

    pub(super) async fn bytes(url: &str) -> (u16, Vec<u8>) {
        let r = reqwest::get(url).await.unwrap();
        (r.status().as_u16(), r.bytes().await.unwrap().to_vec())
    }

    pub(super) async fn open_shared(server: &MockServer, path: &str) -> (RelayServer, Url) {
        let relay_server = RelayServer::new(Http::new());
        relay_server.keep_pools(true);
        let playback = Playback { relay: Some(Relay::default()), ..Url::parse(&format!("{}{path}", server.uri())).unwrap().into() };
        let shared = relay_server.relay(provider(), Config::new(), playback, Sharing::Allowed).await.unwrap();
        (relay_server, shared.url)
    }

    pub(super) const DATED: &str = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-PROGRAM-DATE-TIME:2026-12-08T20:00:00.000Z\n#EXTINF:5.005,\na.ts\n#EXTINF:5.005,\nb.ts\n";

    #[tokio::test]
    async fn a_shared_view_keeps_the_segments_the_player_fetched_by_their_date() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        let (relay, local) = open_shared(&server, "/live/index.m3u8").await;
        let pool = relay.pool(local.as_str()).expect("a shared view has a pool");
        let (_, _, playlist) = get(local.as_str(), None).await;
        assert!(pool.chunks().is_empty(), "nothing fetched yet");
        let (status, body) = bytes(&addresses(&playlist)[1]).await;
        assert_eq!(status, 200);
        assert_eq!(pool.chunks(), [Held { id: 1_796_760_005_005, duration: 5_005 }]);
        assert_eq!(pool.chunk(1_796_760_005_005).as_deref(), Some(&body[..]));
        get(&addresses(&playlist)[1], Some("bytes=10-")).await;
        assert_eq!(pool.chunks().len(), 1, "a part of a segment is not kept");
    }

    #[tokio::test]
    async fn a_shared_view_keeps_nothing_outside_a_sync_session() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        let (relay, local) = open_shared(&server, "/live/index.m3u8").await;
        let pool = relay.pool(local.as_str()).unwrap();
        let (_, _, playlist) = get(local.as_str(), None).await;
        bytes(&addresses(&playlist)[1]).await;
        assert_eq!(pool.chunks().len(), 1);
        relay.keep_pools(false);
        assert!(pool.chunks().is_empty(), "the session ended");
        bytes(&addresses(&playlist)[1]).await;
        assert!(pool.chunks().is_empty(), "no session");
        assert!(relay.pool(local.as_str()).is_none(), "nothing the group sends back is kept");
        relay.keep_pools(true);
        bytes(&addresses(&playlist)[1]).await;
        assert_eq!(pool.chunks().len(), 1, "a new session");
    }

    #[tokio::test]
    async fn only_a_shared_clear_dated_live_stream_has_chunks_to_pass_on() {
        let server = MockServer::start().await;
        Mock::given(path("/plain/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(&server).await;
        let keyed = DATED.replace("#EXT-X-PROGRAM-DATE-TIME", "#EXT-X-KEY:METHOD=AES-128,URI=\"k.bin\"\n#EXT-X-PROGRAM-DATE-TIME");
        Mock::given(path("/keyed/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(keyed, "application/vnd.apple.mpegurl")).mount(&server).await;
        let ended = format!("{DATED}#EXT-X-ENDLIST\n");
        Mock::given(path("/vod/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(ended, "application/vnd.apple.mpegurl")).mount(&server).await;
        for dir in ["plain", "keyed", "vod"] {
            Mock::given(path(format!("/{dir}/a.ts"))).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        }

        let (relay, local) = open(&server, "/plain/index.m3u8", Relay::default()).await;
        assert!(relay.pool(local.as_str()).is_none(), "not shared");
        assert!(relay.pool("nightglass-decoded://anything").is_none());
        for dir in ["keyed", "vod"] {
            let (relay, local) = open_shared(&server, &format!("/{dir}/index.m3u8")).await;
            let (_, _, playlist) = get(local.as_str(), None).await;
            bytes(&addresses(&playlist)[0]).await;
            assert!(relay.pool(local.as_str()).unwrap().chunks().is_empty(), "{dir}");
        }
    }

    #[tokio::test]
    async fn a_view_passed_on_plays_from_its_own_playlist_on_the_broadcaster_s_clock() {
        let relay = RelayServer::new(Http::new());
        let restream = relay.restream();
        let url = restream.url().await.unwrap();
        let waiting = tokio::spawn(get_owned(url.to_string()));
        restream.push(Held { id: 1_796_760_000_000, duration: 5_005 }, transport_stream(90_000));
        let (status, ct, playlist) = waiting.await.unwrap();
        assert_eq!((status, ct.as_deref()), (200, Some("application/vnd.apple.mpegurl")));
        assert!(playlist.contains("#EXT-X-PROGRAM-DATE-TIME:2026-12-08T20:00:00.000Z\n#EXTINF:5.005,\n1796760000000.ts\n"), "{playlist}");
        let clock = relay.new_load(url.as_str()).expect("a clock");
        let segment = url.join("1796760000000.ts").unwrap();
        assert_eq!(bytes(segment.as_str()).await, (200, transport_stream(90_000)));
        assert_eq!(clock.wall_ms(1.0), Some(1_796_760_000_000));
        assert_eq!(bytes(url.join("1.ts").unwrap().as_str()).await.0, 404);
        drop(restream);
        assert_eq!(get(url.as_str(), None).await.0, 404, "gone with its handle");
    }

    async fn get_owned(url: String) -> (u16, Option<String>, String) {
        get(&url, None).await
    }

    /// What `pool` keeps of a response whose body is `frames`, announced `length` long.
    async fn kept_of(frames: Vec<std::io::Result<Frame<Bytes>>>, length: Option<usize>) -> Vec<Held> {
        let pool = Arc::new(Pool::default());
        let mut response = Response::new(BodyExt::boxed_unsync(StreamBody::new(futures_util::stream::iter(frames))));
        if let Some(length) = length {
            response.headers_mut().insert(CONTENT_LENGTH, HeaderValue::from(length));
        }
        let _ = keep(response, pool.clone(), Held { id: 1, duration: 2_000 }).into_body().collect().await;
        pool.chunks()
    }

    #[tokio::test]
    async fn a_segment_is_kept_whole_and_only_whole() {
        let data = |b: &'static [u8]| Ok(Frame::data(Bytes::from_static(b)));
        let cut = || Err(std::io::Error::other("cut"));
        assert_eq!(kept_of(vec![data(b"ab"), data(b"c")], None).await.len(), 1);
        assert!(kept_of(vec![data(b"ab"), cut()], None).await.is_empty(), "a body cut on the way");
        assert_eq!(kept_of(vec![data(b"abc"), cut()], Some(3)).await.len(), 1, "whole at its announced length, before its end");
    }

    #[tokio::test]
    async fn a_shared_view_no_longer_played_lets_its_pool_go() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        let (relay, local) = open_shared(&server, "/live/index.m3u8").await;
        let (_, _, playlist) = get(local.as_str(), None).await;
        bytes(&addresses(&playlist)[1]).await;
        let pool = relay.pool(local.as_str()).unwrap();
        tokio::time::sleep(SWEEP_EVERY * 3).await;
        assert_eq!(pool.chunks().len(), 1, "still played");
        let Some(Served::Relayed(session)) = relay.served(relay.token_of(local.as_str()).unwrap()) else { panic!("not served") };
        *lock(&session.used) = Instant::now() - POOL_IDLE;
        let swept = async {
            while !pool.chunks().is_empty() {
                tokio::time::sleep(SWEEP_EVERY).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), swept).await.expect("swept without another session opening");
        assert!(relay.pool(local.as_str()).is_some(), "the view itself is still served");
    }
}
