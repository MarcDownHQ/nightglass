use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{MutexGuard, Notify, OnceCell, OwnedMutexGuard, watch};
use url::Url;

use crate::journal::{self, Entry, Journal};
use crate::refusals::{Refusals, refuses};
use crate::{Config, ConfigExt, IptvError, Result, xmltv};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const REDIRECTS: usize = 10;
/// How long a video waits for what its account is still being asked.
const GIVE_WAY: Duration = Duration::from_secs(3);
/// How long a provider may still count the connection of a video that stopped.
const AFTER_VIDEO: Duration = Duration::from_secs(2);
/// What the next video of an account with one connection leaves the provider to notice that the one before is over. Channels
/// passed over in the meantime never open.
const HANDOVER: Duration = Duration::from_millis(if cfg!(test) { 60 } else { 400 });
/// Nothing else is asked of a server for this long before a guide starts: between two lists it would only be cut short.
const LULL: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 500 });
/// Between a refused video and its next attempt, the question whether a connection is free included.
const RETRY: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
/// Pictures asked of one server at once.
const PICTURES: usize = 4;
/// How long pictures leave a provider alone after it refused something that matters more.
const NO_PICTURES: Duration = Duration::from_secs(60);
/// The view of the main player, where `Http::plays` opens videos.
const MAIN: &str = "main";
/// How long an idle connection to an Xtream account stays open for the next request, twice that at most. A provider may
/// count it beside the video that starts next.
const ACCOUNT_IDLE: Duration = Duration::from_secs(1);
/// The name every request gives, lists and videos alike. A provider that sorts players by name sees one, in every version.
pub const USER_AGENT: &str = "Nightglass";
/// Log target of what is asked of an Xtream account: kinds of requests and outcomes, never an address.
pub const ACCOUNT_LOG: &str = "nightglass::account";

/// The HTTP client every source shares. Cheap to clone.
#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
    /// For requests to Xtream accounts, which let go of their connection sooner.
    account: reqwest::Client,
    browsers: Arc<Mutex<HashMap<Browser, wreq::Client>>>,
    lanes: Arc<Mutex<HashMap<AccountKey, Arc<Lane>>>>,
    /// By host: a panel listens on several ports.
    lists: Arc<Mutex<HashMap<String, Arc<Lists>>>>,
    playing: Arc<watch::Sender<Playing>>,
    /// By view, what its player was last given. Held while it is given something else.
    doors: Arc<Mutex<HashMap<String, Door>>>,
    refusals: Arc<Refusals>,
    /// Pictures missing on a provider's server, which space the next pictures and nothing else.
    missing: Arc<Refusals>,
    pictures: Arc<Mutex<HashMap<String, Arc<tokio::sync::Semaphore>>>>,
    /// The servers of the sources, and the name each is given when it is not the app's own.
    homes: Arc<Mutex<HashMap<String, Option<Arc<str>>>>>,
    journal: Arc<Journal>,
    /// What this handle says instead of `USER_AGENT`.
    agent: Option<Arc<str>>,
}

type Door = Arc<tokio::sync::Mutex<Option<Url>>>;

/// A video about to be given to a view's player. Nothing else is, and nothing of the view is stopped to make room, until
/// this is dropped.
pub struct Opening {
    playing: Arc<watch::Sender<Playing>>,
    view: String,
    told: u64,
    _door: OwnedMutexGuard<Option<Url>>,
}

impl Opening {
    /// False once the view was told something else, a stop included: its player must not go on with the video.
    pub fn wanted(&self) -> bool {
        self.playing.borrow().last(&self.view) == Some(self.told)
    }
}

/// What each view was last told to open: the main player, a tile of multi-view, a television.
#[derive(Default)]
struct Playing {
    told: u64,
    views: HashMap<String, (u64, Option<Url>)>,
}

impl Playing {
    fn tell(&mut self, view: &str, url: Option<Url>) -> (u64, Option<Url>) {
        self.told += 1;
        let before = self.views.insert(view.into(), (self.told, url));
        (self.told, before.and_then(|(_, url)| url))
    }

    fn last(&self, view: &str) -> Option<u64> {
        self.views.get(view).map(|(told, _)| *told)
    }

    fn urls(&self) -> impl Iterator<Item = &Url> {
        self.views.values().filter_map(|(_, url)| url.as_ref())
    }
}

tokio::task_local! {
    static BY_APP: ();
}

/// Runs `work` as the app's own choice rather than the viewer's, for the journal.
pub async fn by_app<F: Future>(work: F) -> F::Output {
    BY_APP.scope((), work).await
}

fn chosen_by_app() -> bool {
    BY_APP.try_with(|_| ()).is_ok()
}

/// One request to a provider, from its turn to its outcome.
struct Asked<'a> {
    http: &'a Http,
    url: Url,
    turn: Option<OwnedMutexGuard<()>>,
    auto: bool,
    started: tokio::time::Instant,
    open: usize,
    bytes: u64,
    outcome: Option<String>,
}

impl Asked<'_> {
    /// The server answered. Its mood is known before the body arrives, except for a sign-in: see `accepted`.
    fn answered(&mut self, response: &reqwest::Response) -> Result<()> {
        let status = response.status().as_u16();
        if response.status().is_success() {
            return Ok(());
        }
        if refuses(status) {
            self.http.refusals.refused(&self.url);
        }
        self.turn = None;
        self.outcome = Some(status.to_string());
        let after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(retry_after);
        Err(match after {
            Some(seconds) => IptvError::Later { status, seconds },
            None => IptvError::Http(status),
        })
    }

    /// The answer is no refusal: whoever waits for the server can go on.
    fn accepted(&mut self) {
        self.http.refusals.accepted(&self.url, self.started);
        self.turn = None;
    }

    fn lost(&mut self, e: reqwest::Error) -> IptvError {
        self.outcome = Some("failed".into());
        network(e)
    }

    fn done(&mut self) {
        self.outcome = Some("ok".into());
    }
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let Http { journal, .. } = self.http;
        journal.note(&self.url, Entry {
            what: journal::kind(&self.url),
            auto: self.auto,
            outcome: self.outcome.take().unwrap_or_else(|| "stopped".into()),
            ms: self.started.elapsed().as_millis() as u64,
            bytes: self.bytes,
            open: self.open,
            ..Default::default()
        });
        journal.closes(&self.url);
    }
}

/// `Retry-After` in seconds, given as such or as a date. A day at most.
fn retry_after(value: &str) -> Option<u64> {
    let seconds = value.trim().parse().ok().or_else(|| {
        let date = xmltv::http_date(value.trim())?;
        Some((date - journal::now_ms() / 1_000).max(0) as u64)
    })?;
    Some(seconds.min(86_400))
}

/// An Xtream account: its server's origin, and the part its streams' paths share, `/user/password/`.
#[derive(Clone, PartialEq, Eq, Hash)]
struct AccountKey(String, String);

impl AccountKey {
    fn of(url: &Url) -> Option<Self> {
        let field = |name| url.query_pairs().find(|(k, v)| k == name && !v.is_empty()).map(|(_, v)| v);
        let mut path = url.clone();
        path.path_segments_mut().ok()?.clear().extend([field("username")?, field("password")?]).push("");
        Some(AccountKey(url.origin().ascii_serialization(), path.path().into()))
    }

    fn streams(&self, url: &Url) -> bool {
        url.origin().ascii_serialization() == self.0 && url.path().contains(&self.1)
    }
}

/// The lists and guides asked of a server, one at a time whatever its accounts allow.
#[derive(Default)]
struct Lists {
    turn: Arc<tokio::sync::Mutex<()>>,
    /// Held by the one list of films or series that is asked for or next, so that no other list waits behind two.
    titles: Arc<tokio::sync::Mutex<()>>,
    /// Told of each list, for a guide's long download to give up its turn.
    wanted: Notify,
}

/// Held while a list is on its way.
pub(crate) struct ListTurn {
    // Released first: a short list goes before the next long one.
    _turn: OwnedMutexGuard<()>,
    _titles: Option<OwnedMutexGuard<()>>,
}

/// What is asked of an account for no one in particular.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Errand {
    /// Short, and no list: a new source hears at once whether its password is right.
    SignIn,
    List,
    /// Films or series, the longest lists.
    Titles,
}

/// What an Xtream account is being asked for. Until it says it allows several connections, one thing at a time.
#[derive(Default)]
pub(crate) struct Lane {
    parallel: AtomicBool,
    turn: tokio::sync::Mutex<()>,
    /// Told of each request, for the guide's long download to give up its turn.
    wanted: Notify,
    /// The series being asked for: its page wants the episodes and the plot, which come in one answer.
    asking: Mutex<Option<(Url, Arc<Answer>)>>,
    /// When a video of the account last stopped.
    left: Mutex<Option<tokio::time::Instant>>,
    /// Until when lists leave the account to a video it refused, which is asked for again.
    retried: Mutex<Option<tokio::time::Instant>>,
}

type Answer = OnceCell<Result<Value>>;

impl Lane {
    pub(crate) fn parallel(&self) -> bool {
        self.parallel.load(Ordering::Relaxed)
    }

    pub(crate) fn set_parallel(&self, on: bool) {
        self.parallel.store(on, Ordering::Relaxed);
    }

    /// Whether something plays from `account`, which has no second connection for a list.
    fn busy(&self, account: &AccountKey, playing: &Playing) -> bool {
        !self.parallel() && playing.urls().any(|url| account.streams(url))
    }

    fn leaves(&self) {
        *self.left.lock().unwrap_or_else(|e| e.into_inner()) = Some(tokio::time::Instant::now());
    }

    /// Until the provider had the time to see the last video end.
    async fn handover(&self) {
        let left = *self.left.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(left) = left {
            tokio::time::sleep_until(left + HANDOVER).await;
        }
    }

    fn awaits_retry(&self) {
        *self.retried.lock().unwrap_or_else(|e| e.into_inner()) = Some(tokio::time::Instant::now() + RETRY);
    }

    /// Until a moment after `account` stops playing. At once when it plays nothing or allows several connections.
    async fn quiet(&self, account: &AccountKey, playing: &mut watch::Receiver<Playing>) {
        loop {
            if self.busy(account, &playing.borrow_and_update()) {
                // The sender is in `Http`, which the caller borrows.
                let _ = playing.wait_for(|playing| !self.busy(account, playing)).await;
                tokio::time::sleep(AFTER_VIDEO).await;
                continue;
            }
            let retried = *self.retried.lock().unwrap_or_else(|e| e.into_inner());
            match retried.filter(|&until| !self.parallel() && until > tokio::time::Instant::now()) {
                Some(until) => tokio::time::sleep_until(until).await,
                None => return,
            }
        }
    }

    /// Once `account` plays something it has no second connection for.
    async fn cut(&self, account: &AccountKey, mut playing: watch::Receiver<Playing>) {
        if playing.wait_for(|playing| self.busy(account, playing)).await.is_err() {
            std::future::pending().await
        }
    }

    /// Held while a request runs; none for an account that allows several.
    pub(crate) async fn enter(&self) -> Option<MutexGuard<'_, ()>> {
        if self.parallel() {
            return None;
        }
        self.wanted.notify_waiters();
        Some(self.turn.lock().await)
    }

    /// `ask`, or the answer of the same request when it is already on its way.
    pub(crate) async fn shared(&self, url: Url, ask: impl Future<Output = Result<Value>>) -> Result<Value> {
        let cell = {
            let mut asking = self.asking.lock().unwrap_or_else(|e| e.into_inner());
            match &*asking {
                Some((same, cell)) if *same == url => cell.clone(),
                _ => asking.insert((url, Arc::default())).1.clone(),
            }
        };
        let answer = cell.get_or_init(|| ask).await.clone();
        let mut asking = self.asking.lock().unwrap_or_else(|e| e.into_inner());
        if asking.as_ref().is_some_and(|(_, current)| Arc::ptr_eq(current, &cell)) {
            *asking = None;
        }
        answer
    }
}

/// Logs how a request to an Xtream account ended. The error's own text can hold its address.
pub(crate) fn outcome<T>(what: &str, answer: &Result<T>) {
    match answer {
        Ok(_) => log::info!(target: ACCOUNT_LOG, "{what}: ok"),
        Err(IptvError::Http(status) | IptvError::Later { status, .. }) => log::info!(target: ACCOUNT_LOG, "{what}: {status}"),
        Err(_) => log::info!(target: ACCOUNT_LOG, "{what}: failed"),
    }
}

/// A desktop browser whose TLS and HTTP/2 handshake a request presents, for servers that turn other clients away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Browser {
    Chrome,
    Edge,
    Firefox,
    Safari,
}

impl Browser {
    fn client(self) -> Result<wreq::Client> {
        use wreq_util::Emulation;
        let emulation = match self {
            Browser::Chrome => Emulation::Chrome149,
            Browser::Edge => Emulation::Edge148,
            Browser::Firefox => Emulation::Firefox151,
            Browser::Safari => Emulation::Safari26,
        };
        wreq::Client::builder()
            .emulation(emulation)
            .redirect(wreq::redirect::Policy::limited(REDIRECTS))
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .map_err(network_as_browser)
    }
}

/// Any request: what `Http::send` and `Http::open` take.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// Sent with this browser's handshake rather than the app's own.
    pub browser: Option<Browser>,
}

impl Request {
    pub fn get(url: Url) -> Self {
        Request { method: "GET".into(), url, headers: Vec::new(), body: None, browser: None }
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

impl Http {
    pub fn new() -> Self {
        let client = || {
            reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
        };
        let account = client().pool_idle_timeout(ACCOUNT_IDLE).build().expect("HTTP client");
        let client = client().build().expect("HTTP client");
        Http { client, account, browsers: Default::default(), lanes: Default::default(), lists: Default::default(), playing: Arc::new(watch::channel(Playing::default()).0), doors: Default::default(), refusals: Default::default(), missing: Default::default(), pictures: Default::default(), homes: Default::default(), journal: Default::default(), agent: None }
    }

    fn get(&self, url: Url) -> reqwest::RequestBuilder {
        if AccountKey::of(&url).is_some() { self.account.get(url) } else { self.client.get(url) }
    }

    /// The same client, under the name `config` gives the app.
    pub fn named(&self, config: &Config) -> Self {
        Http { agent: config.agent().map(Into::into), ..self.clone() }
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// A request to a provider, once its server can be asked.
    async fn ask(&self, url: &Url) -> Asked<'_> {
        let turn = self.refusals.turn(url).await;
        Asked { http: self, url: url.clone(), turn, auto: chosen_by_app(), started: tokio::time::Instant::now(), open: self.journal.opens(url), bytes: 0, outcome: None }
    }

    /// The player could not open `url`, an address of an account known here: what comes next waits as after any refusal.
    pub fn video_refused(&self, url: &Url, status: u16) {
        if refuses(status) && let Some(lane) = self.streaming(url) {
            self.refusals.refused(url);
            // A missing video is not asked for again.
            if !matches!(status, 404 | 410) {
                lane.awaits_retry();
            }
            self.journal.note(url, Entry { what: "video".into(), outcome: status.to_string(), ..Default::default() });
        }
    }

    /// A connection the player held to `url` is over: `complete`, `cut`, `timed out`, `closed` by the player, `failed`, or the
    /// status it was refused with.
    pub fn video_connection(&self, url: &Url, outcome: &str, ms: u64, bytes: u64) {
        log::info!(target: ACCOUNT_LOG, "video connection: {outcome} after {ms} ms, {} KB", bytes / 1024);
        self.journal.note(url, Entry { what: journal::CONNECTION.into(), outcome: outcome.into(), ms, bytes, ..Default::default() });
    }

    /// The player opened `url`: the server of its account accepts again.
    pub fn video_opened(&self, url: &Url) {
        if self.streaming(url).is_some() {
            self.refusals.opened(url);
        }
    }

    /// The lane of the Xtream account `url` signs in to, none for any other address.
    pub(crate) fn lane(&self, url: &Url) -> Option<Arc<Lane>> {
        Some(self.lanes.lock().unwrap_or_else(|e| e.into_inner()).entry(AccountKey::of(url)?).or_default().clone())
    }

    /// The lane of the account `url` streams from, when it is known here.
    fn streaming(&self, url: &Url) -> Option<Arc<Lane>> {
        let lanes = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
        lanes.iter().find(|(account, _)| account.streams(url)).map(|(_, lane)| lane.clone())
    }

    /// Whether the main player opens `url`, none when it stops. See `plays_in`.
    pub async fn plays(&self, url: Option<Url>) -> bool {
        self.plays_in(MAIN, url, async {}).await.is_some()
    }

    /// Tells what `view` is about to open, none for an address known to be no account's. With one connection, what the view still has open from the
    /// same account is over first: `stop` ends it and the provider gets a moment to see it. Then the list or guide the
    /// account is being asked for gives way. None as soon as the view is told something else: `url` must not open.
    pub async fn plays_in(&self, view: &str, url: Option<Url>, stop: impl Future<Output = ()>) -> Option<Opening> {
        let mut told = 0;
        let mut before = None;
        self.playing.send_modify(|playing| (told, before) = playing.tell(view, url.clone()));
        // What stopped by itself or by the viewer left its account then.
        let replaces = before.is_some();
        if let Some(lane) = before.and_then(|url| self.streaming(&url)) {
            lane.leaves();
        }
        let door = self.doors.lock().unwrap_or_else(|e| e.into_inner()).entry(view.to_owned()).or_default().clone();
        // Held to the end: a stop meant for the video before this one must not reach the one after.
        let mut held = door.lock_owned().await;
        if self.playing.borrow().last(view) != Some(told) {
            return None;
        }
        let opening = |door| Some(Opening { playing: self.playing.clone(), view: view.to_owned(), told, _door: door });
        let Some(url) = url else {
            *held = None;
            return opening(held);
        };
        let lane = self.streaming(&url).filter(|lane| !lane.parallel());
        if replaces && let Some(lane) = &lane && held.as_ref().and_then(|url| self.streaming(url)).is_some_and(|other| Arc::ptr_eq(lane, &other)) {
            stop.await;
            *held = None;
            lane.leaves();
        }
        let mut told_since = self.playing.subscribe();
        tokio::select! {
            biased;
            () = async { let _ = told_since.wait_for(|playing| playing.last(view) != Some(told)).await; } => return None,
            () = async {
                if let Some(lane) = &lane {
                    lane.handover().await;
                    let free = tokio::time::timeout(GIVE_WAY, lane.turn.lock()).await.is_ok();
                    log::info!(target: ACCOUNT_LOG, "video opens{}", if free { "" } else { ", with a request still running" });
                }
                self.refusals.spaced(&url).await;
            } => {}
        }
        self.journal.note(&url, Entry { what: "video".into(), outcome: "opens".into(), ..Default::default() });
        *held = Some(url);
        opening(held)
    }

    /// `view` stopped, whatever it was told to open.
    pub fn stopped(&self, view: &str) {
        self.ended(view, |_| true);
    }

    /// `view` stopped, unless it was told to open something else than what `matches` since.
    pub fn ended(&self, view: &str, matches: impl Fn(&Url) -> bool) {
        let mut before = None;
        self.playing.send_if_modified(|playing| {
            if !playing.views.get(view).and_then(|(_, url)| url.as_ref()).is_some_and(&matches) {
                return false;
            }
            before = playing.tell(view, None).1;
            true
        });
        if let Some(lane) = before.and_then(|url| self.streaming(&url)) {
            lane.leaves();
        }
    }

    fn lists(&self, url: &Url) -> Arc<Lists> {
        self.lists.lock().unwrap_or_else(|e| e.into_inner()).entry(url.host_str().unwrap_or_default().into()).or_default().clone()
    }

    /// The turn of a list to be asked of the server of `url`, held until it has come. None for a local file or a sign-in.
    pub(crate) async fn list_turn(&self, url: &Url, errand: Errand) -> Option<ListTurn> {
        if errand == Errand::SignIn || url.host_str().is_none() {
            return None;
        }
        let lists = self.lists(url);
        lists.wanted.notify_waiters();
        let titles = if errand == Errand::Titles { Some(lists.titles.clone().lock_owned().await) } else { None };
        // A guide may have started meanwhile.
        lists.wanted.notify_waiters();
        Some(ListTurn { _turn: lists.turn.clone().lock_owned().await, _titles: titles })
    }

    /// `ask`, for what no one waits for: a list, in its turn. With one connection it also waits while a video of `account` plays, and is
    /// asked again after one that cuts in.
    pub(crate) async fn aside<F: Future>(&self, account: &Url, errand: Errand, ask: impl Fn() -> F) -> F::Output {
        let (Some(of), Some(lane)) = (AccountKey::of(account), self.lane(account)) else { return ask().await };
        let mut playing = self.playing.subscribe();
        loop {
            lane.quiet(&of, &mut playing).await;
            // A video that plays meanwhile has the account to itself, and a moment after it: back to `quiet`.
            let _list = tokio::select! {
                biased;
                _ = lane.cut(&of, playing.clone()) => continue,
                turn = self.list_turn(account, errand) => turn,
            };
            let _turn = lane.enter().await;
            tokio::select! {
                biased;
                _ = lane.cut(&of, playing.clone()) => log::info!(target: ACCOUNT_LOG, "list waits for the video"),
                answer = ask() => return answer,
            }
        }
    }

    /// A playlist or guide: a local file (`file:` URL) or a download.
    pub async fn fetch(&self, url: &Url) -> Result<Vec<u8>> {
        if url.scheme() == "file" {
            let path = url.to_file_path().map_err(|_| IptvError::File(url.to_string()))?;
            return std::fs::read(&path).map_err(|e| IptvError::File(format!("{}: {e}", path.display())));
        }
        self.data(url.clone(), &[]).await
    }

    /// A guide on disk, to be read without holding it in memory: a local file as is, a download
    /// written to a temporary file as it arrives (removed when the returned value is dropped).
    pub async fn to_disk(&self, url: &Url) -> Result<OnDisk> {
        if url.scheme() == "file" {
            let path = url.to_file_path().map_err(|_| IptvError::File(url.to_string()))?;
            return Ok(OnDisk { path, temporary: false });
        }
        let (of, lane, lists) = (AccountKey::of(url), self.lane(url).unwrap_or_default(), self.lists(url));
        let mut playing = self.playing.subscribe();
        loop {
            if let Some(of) = &of {
                lane.quiet(of, &mut playing).await;
            }
            // Listening before its turn comes: a list, or what the viewer asks of the account, made meanwhile goes first.
            let (listed, wanted) = (lists.wanted.notified(), lane.wanted.notified());
            tokio::pin!(listed, wanted);
            listed.as_mut().enable();
            wanted.as_mut().enable();
            let cut = async {
                match &of {
                    Some(of) => lane.cut(of, playing.clone()).await,
                    None => std::future::pending().await,
                }
            };
            tokio::pin!(cut);
            let _list = tokio::select! {
                biased;
                _ = &mut cut => continue,
                turn = lists.turn.lock() => turn,
            };
            let _turn = if of.is_none() || lane.parallel() { None } else { Some(lane.turn.lock().await) };
            tokio::select! {
                biased;
                _ = listed => {}
                _ = wanted => {}
                _ = &mut cut => log::info!(target: ACCOUNT_LOG, "guide waits for the video"),
                file = async {
                    tokio::time::sleep(LULL).await;
                    self.download(url).await
                } => {
                    if of.is_some() {
                        outcome("guide", &file);
                    }
                    return file;
                }
            }
        }
    }

    pub(crate) async fn download(&self, url: &Url) -> Result<OnDisk> {
        use std::io::Write;
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("nightglass-{}-{n}.download", std::process::id()));
        let disk = OnDisk { path, temporary: true };
        let mut file = std::io::BufWriter::new(std::fs::File::create(&disk.path).map_err(|e| IptvError::File(e.to_string()))?);
        self.each_chunk(url, |chunk| file.write_all(chunk).map_err(|e| IptvError::File(e.to_string()))).await?;
        file.flush().map_err(|e| IptvError::File(e.to_string()))?;
        Ok(disk)
    }

    /// A playlist read piece by piece as it arrives (or from disk), without holding the whole file.
    pub async fn each_chunk(&self, url: &Url, mut f: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
        if url.scheme() == "file" {
            use std::io::Read;
            let path = url.to_file_path().map_err(|_| IptvError::File(url.to_string()))?;
            let mut file = std::fs::File::open(&path).map_err(|e| IptvError::File(format!("{}: {e}", path.display())))?;
            let mut buf = vec![0; 1 << 16];
            loop {
                let n = file.read(&mut buf).map_err(|e| IptvError::File(format!("{}: {e}", path.display())))?;
                if n == 0 {
                    return Ok(());
                }
                f(&buf[..n])?;
            }
        }
        let mut asked = self.ask(url).await;
        let mut response = under(self.get(url.clone()), &self.agent).send().await.map_err(|e| asked.lost(e))?;
        asked.answered(&response)?;
        asked.accepted();
        while let Some(chunk) = response.chunk().await.map_err(|e| asked.lost(e))? {
            asked.bytes += chunk.len() as u64;
            f(&chunk)?;
        }
        asked.done();
        Ok(())
    }

    pub const SEND_LIMIT: usize = 128 << 20;

    /// Any request, its answer returned whatever the status. http(s) only.
    pub async fn send(&self, request: Request) -> Result<Response> {
        let mut response = self.open(request).await?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > Self::SEND_LIMIT {
                return Err(IptvError::Network(format!("response larger than {} MB", Self::SEND_LIMIT >> 20)));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response { status: response.status, headers: response.headers, body })
    }

    /// Any request, its body read as it arrives. http(s) only.
    pub async fn open(&self, request: Request) -> Result<Opened> {
        if !matches!(request.url.scheme(), "http" | "https") {
            return Err(IptvError::Network(format!("{} addresses can't be fetched", request.url.scheme())));
        }
        let invalid = || IptvError::Network(format!("invalid method {}", request.method));
        match request.browser {
            None => {
                let method = reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|_| invalid())?;
                let mut builder = self.client.request(method, request.url);
                for (name, value) in &request.headers {
                    builder = builder.header(name, value);
                }
                if let Some(body) = request.body {
                    builder = builder.body(body);
                }
                let response = builder.send().await.map_err(network)?;
                Ok(Opened {
                    url: response.url().clone(),
                    status: response.status().as_u16(),
                    headers: header_list(response.headers(), |v| v.to_str().ok()),
                    body: BodyReader(Body::App(response)),
                })
            }
            Some(browser) => {
                let client = self.browser(browser)?;
                let method = wreq::Method::from_bytes(request.method.as_bytes()).map_err(|_| invalid())?;
                let mut builder = client.request(method, request.url.as_str());
                for (name, value) in &request.headers {
                    builder = builder.header(name, value);
                }
                if let Some(body) = request.body {
                    builder = builder.body(body);
                }
                let response = builder.send().await.map_err(network_as_browser)?;
                Ok(Opened {
                    url: Url::parse(&response.uri().to_string()).unwrap_or(request.url),
                    status: response.status().as_u16(),
                    headers: header_list(response.headers(), |v| v.to_str().ok()),
                    body: BodyReader(Body::Browser(Box::pin(response.bytes_stream()))),
                })
            }
        }
    }

    fn browser(&self, browser: Browser) -> Result<wreq::Client> {
        let mut clients = self.browsers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = clients.get(&browser) {
            return Ok(client.clone());
        }
        let client = browser.client()?;
        clients.insert(browser, client.clone());
        Ok(client)
    }

    pub(crate) async fn data(&self, url: Url, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        self.data_if(url, headers, |_| Ok(())).await
    }

    /// `data`, refused by its server when `judge` says so: a sign-in is answered with a 200 either way.
    async fn data_if(&self, url: Url, headers: &[(&str, &str)], judge: impl FnOnce(&[u8]) -> Result<()>) -> Result<Vec<u8>> {
        let mut asked = self.ask(&url).await;
        let mut request = self.get(url);
        if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("User-Agent")) {
            request = under(request, &self.agent);
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = request.send().await.map_err(|e| asked.lost(e))?;
        asked.answered(&response)?;
        let body = response.bytes().await.map_err(|e| asked.lost(e))?.to_vec();
        asked.bytes = body.len() as u64;
        if let Err(e) = judge(&body) {
            self.refusals.refused(&asked.url);
            asked.outcome = Some("refused".into());
            return Err(e);
        }
        asked.accepted();
        asked.done();
        Ok(body)
    }

    /// A picture of `limit` bytes at most. Its server is asked for few at a time. A provider's own server is asked for one at
    /// a time, and only a while after one was missing: a list of channels can hold hundreds of dead logos.
    pub async fn picture(&self, url: &Url, limit: usize) -> Result<Vec<u8>> {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(IptvError::Network(format!("{} addresses can't be fetched", url.scheme())));
        }
        let host = url.host_str().unwrap_or_default().to_owned();
        let gate = self.pictures.lock().unwrap_or_else(|e| e.into_inner()).entry(host).or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(PICTURES))).clone();
        let provider = self.provides(url);
        let _place = gate.acquire_many_owned(if provider { PICTURES as u32 } else { 1 }).await;
        if !provider {
            return match self.picture_from(self.client.get(url.clone()), limit).await {
                // Servers of logos that sort visitors by their browser.
                Err(IptvError::Http(403 | 503)) => {
                    let answer = self.open(Request { browser: Some(Browser::Chrome), ..Request::get(url.clone()) }).await?;
                    if !(200..300).contains(&answer.status) {
                        return Err(IptvError::Http(answer.status));
                    }
                    let mut answer = answer;
                    let mut data = Vec::new();
                    while let Some(chunk) = answer.chunk().await? {
                        grow(&mut data, &chunk, limit)?;
                    }
                    Ok(data)
                }
                answer => answer,
            };
        }
        self.refusals.calm(url, NO_PICTURES).await;
        let _turn = self.missing.turn(url).await;
        let sent = tokio::time::Instant::now();
        let agent = url.host_str().and_then(|host| self.homes.lock().unwrap_or_else(|e| e.into_inner()).get(host).cloned().flatten());
        let answer = self.picture_from(under(self.client.get(url.clone()), &agent), limit).await;
        match &answer {
            Ok(_) => self.missing.accepted(url, sent),
            Err(IptvError::Http(status) | IptvError::Later { status, .. }) => {
                match status {
                    404 | 410 => self.missing.refused(url),
                    403 => {
                        self.missing.refused(url);
                        self.refusals.refused_picture(url);
                    }
                    _ if refuses(*status) => self.refusals.refused(url),
                    _ => {}
                }
                self.journal.note(url, Entry { what: "picture".into(), auto: true, outcome: status.to_string(), ms: sent.elapsed().as_millis() as u64, ..Default::default() });
            }
            Err(_) => {}
        }
        answer
    }

    async fn picture_from(&self, request: reqwest::RequestBuilder, limit: usize) -> Result<Vec<u8>> {
        let mut response = request.send().await.map_err(network)?;
        if !response.status().is_success() {
            return Err(IptvError::Http(response.status().as_u16()));
        }
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network)? {
            grow(&mut data, &chunk, limit)?;
        }
        Ok(data)
    }

    /// `url` is the address of a source.
    pub(crate) fn home(&self, url: &Url) {
        if let Some(host) = url.host_str() {
            self.homes.lock().unwrap_or_else(|e| e.into_inner()).insert(host.into(), self.agent.clone());
        }
    }

    /// Whether the server of `url` is that of a source known here, whatever the port.
    fn provides(&self, url: &Url) -> bool {
        if url.host_str().is_some_and(|host| self.homes.lock().unwrap_or_else(|e| e.into_inner()).contains_key(host)) {
            return true;
        }
        let lanes = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
        lanes.keys().any(|AccountKey(origin, _)| Url::parse(origin).is_ok_and(|origin| origin.host_str() == url.host_str()))
    }

    /// The answer of an account, which `judge` tells from a refusal.
    pub(crate) async fn of_account(&self, url: Url, judge: impl Fn(&Value) -> Result<()>) -> Result<Value> {
        // A refusal is short, and a list of channels long to read twice.
        let refusal = |data: &[u8]| if data.len() > 1 << 16 { Ok(()) } else { serde_json::from_slice(data).map_or(Ok(()), |answer| judge(&answer)) };
        let data = self.data_if(url, &[], refusal).await?;
        parsed(&data)
    }

    pub(crate) async fn json(&self, url: Url, headers: &[(&str, &str)]) -> Result<Value> {
        parsed(&self.data(url, headers).await?)
    }
}

fn under(request: reqwest::RequestBuilder, agent: &Option<Arc<str>>) -> reqwest::RequestBuilder {
    match agent {
        Some(agent) => request.header("User-Agent", &**agent),
        None => request,
    }
}

fn grow(data: &mut Vec<u8>, chunk: &[u8], limit: usize) -> Result<()> {
    if data.len() + chunk.len() > limit {
        return Err(IptvError::BadResponse("a picture too large".into()));
    }
    data.extend_from_slice(chunk);
    Ok(())
}

fn parsed(data: &[u8]) -> Result<Value> {
    serde_json::from_slice(data).map_err(|_| IptvError::BadResponse(String::from_utf8_lossy(&data[..data.len().min(120)]).into_owned()))
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// An answer whose body is still on its way.
pub struct Opened {
    /// Where the answer came from, after redirects.
    pub url: Url,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    body: BodyReader,
}

/// The body of an `Opened`, read as it arrives.
pub struct BodyReader(Body);

enum Body {
    App(reqwest::Response),
    Browser(std::pin::Pin<Box<dyn futures_util::Stream<Item = wreq::Result<Bytes>> + Send>>),
}

impl Opened {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// The next piece of the body, none at its end.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>> {
        self.body.chunk().await
    }

    pub fn into_body(self) -> BodyReader {
        self.body
    }
}

impl BodyReader {
    pub async fn chunk(&mut self) -> Result<Option<Bytes>> {
        match &mut self.0 {
            Body::App(r) => r.chunk().await.map_err(network),
            Body::Browser(r) => futures_util::StreamExt::next(r).await.transpose().map_err(network_as_browser),
        }
    }
}

fn header_list<'a, K: ToString + 'a, V: 'a>(headers: impl IntoIterator<Item = (&'a K, &'a V)>, text: impl Fn(&V) -> Option<&str>) -> Vec<(String, String)> {
    headers.into_iter().filter_map(|(k, v)| Some((k.to_string(), text(v)?.to_string()))).collect()
}

/// A file `Http` made or found.
pub struct OnDisk {
    pub path: std::path::PathBuf,
    temporary: bool,
}

impl Drop for OnDisk {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The error chain, without the URL: Xtream URLs carry the password.
fn network(e: reqwest::Error) -> IptvError {
    let mut causes = Vec::new();
    let mut next = std::error::Error::source(&e);
    while let Some(cause) = next {
        causes.push(cause.to_string());
        next = cause.source();
    }
    let mut message = e.without_url().to_string();
    for cause in causes {
        message.push_str(": ");
        message.push_str(&cause);
    }
    IptvError::Network(message)
}

fn network_as_browser(e: wreq::Error) -> IptvError {
    let mut causes = Vec::new();
    let mut next = std::error::Error::source(&e);
    while let Some(cause) = next {
        causes.push(cause.to_string());
        next = cause.source();
    }
    let mut message = e.without_uri().to_string();
    for cause in causes {
        message.push_str(": ");
        message.push_str(&cause);
    }
    IptvError::Network(message)
}

// Panels send numbers as strings and strings as numbers; read both.
pub(crate) fn str(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1" } else { "0" }.to_string()),
        _ => None,
    }
}

pub(crate) fn int(v: Option<&Value>) -> Option<i64> {
    let s = str(v)?;
    s.parse().ok().or_else(|| s.parse::<f64>().ok().map(|d| d as i64))
}

pub(crate) fn double(v: Option<&Value>) -> Option<f64> {
    str(v)?.parse().ok()
}

pub(crate) fn url(v: Option<&Value>) -> Option<Url> {
    Url::parse(str(v)?.trim()).ok()
}

/// The objects of a JSON array; anything else (`{}`, `null`) is an empty list.
pub(crate) fn objects(v: Value) -> Vec<serde_json::Map<String, Value>> {
    match v {
        Value::Array(items) => items
            .into_iter()
            .filter_map(|item| match item {
                Value::Object(o) => Some(o),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The same, one object at a time and never the whole list in memory.
pub(crate) fn each_object(json: impl std::io::Read, f: impl FnMut(serde_json::Map<String, Value>)) -> serde_json::Result<()> {
    struct Rows<F>(F);
    impl<'de, F: FnMut(serde_json::Map<String, Value>)> serde::de::Visitor<'de> for Rows<F> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(mut self, mut seq: A) -> std::result::Result<(), A::Error> {
            while let Some(item) = seq.next_element()? {
                if let Value::Object(row) = item {
                    (self.0)(row);
                }
            }
            Ok(())
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<(), A::Error> {
            while map.next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?.is_some() {}
            Ok(())
        }
        fn visit_unit<E>(self) -> std::result::Result<(), E> {
            Ok(())
        }
        fn visit_bool<E>(self, _: bool) -> std::result::Result<(), E> {
            Ok(())
        }
    }
    let mut json = serde_json::Deserializer::from_reader(json);
    serde::Deserializer::deserialize_any(&mut json, Rows(f))?;
    json.end()
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_string, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[test]
    fn a_list_is_read_one_object_at_a_time() {
        let read = |json: &str| {
            let mut ids = Vec::new();
            each_object(json.as_bytes(), |row| ids.extend(int(row.get("id")))).map(|()| ids).ok()
        };
        assert_eq!(read(r#" [{"id":1},null,{"id":"2"}] "#), Some(vec![1, 2]));
        for empty in ["[]", r#"{"id":1}"#, "null", "false"] {
            assert_eq!(read(empty), Some(vec![]), "{empty}");
        }
        for broken in ["", "<html>", r#"[{"id":1},{"id"#, "[] x"] {
            assert_eq!(read(broken), None, "{broken}");
        }
    }

    #[tokio::test]
    async fn a_download_that_cannot_be_kept_stops() {
        let path = std::env::temp_dir().join(format!("nightglass-chunks-{}", std::process::id()));
        std::fs::write(&path, vec![0; 1 << 18]).unwrap();
        let mut chunks = 0;
        let url = Url::from_file_path(&path).unwrap();
        let read = Http::new().each_chunk(&url, |_| {
            chunks += 1;
            Err(IptvError::File("no space left".into()))
        }).await;
        std::fs::remove_file(path).unwrap();
        assert_eq!(read, Err(IptvError::File("no space left".into())));
        assert_eq!(chunks, 1);
    }

    #[tokio::test]
    async fn send_returns_any_status() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api"))
            .and(header("x-key", "k"))
            .and(body_string("hi"))
            .respond_with(ResponseTemplate::new(418).insert_header("x-reply", "r").set_body_string("teapot"))
            .mount(&server)
            .await;
        let url = Url::parse(&format!("{}/api", server.uri())).unwrap();
        let r = Http::new()
            .send(Request { method: "POST".into(), headers: vec![("x-key".into(), "k".into())], body: Some(b"hi".to_vec()), ..Request::get(url) })
            .await
            .unwrap();
        assert_eq!(r.status, 418);
        assert_eq!(r.body, b"teapot");
        assert!(r.headers.contains(&("x-reply".into(), "r".into())));
    }

    #[tokio::test]
    async fn browser_requests_present_the_browser() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).and(path("/ua")).respond_with(|r: &wiremock::Request| {
            ResponseTemplate::new(200).set_body_string(r.headers.get("user-agent").and_then(|v| v.to_str().ok()).unwrap_or_default())
        })
        .mount(&server)
        .await;
        let url = Url::parse(&format!("{}/ua", server.uri())).unwrap();
        let http = Http::new();
        let app = http.send(Request::get(url.clone())).await.unwrap();
        assert_eq!(app.body, b"Nightglass");
        let chrome = http.send(Request { browser: Some(Browser::Chrome), ..Request::get(url.clone()) }).await.unwrap();
        assert!(String::from_utf8(chrome.body).unwrap().contains("Chrome/"));
        let own = http.send(Request { browser: Some(Browser::Firefox), headers: vec![("User-Agent".into(), "mine".into())], ..Request::get(url) }).await.unwrap();
        assert_eq!(own.body, b"mine");
    }

    #[tokio::test]
    async fn browser_requests_follow_redirects() {
        let server = MockServer::start().await;
        Mock::given(path("/a")).respond_with(ResponseTemplate::new(302).insert_header("location", "/b")).mount(&server).await;
        Mock::given(path("/b")).respond_with(ResponseTemplate::new(200).set_body_string("b")).mount(&server).await;
        let url = Url::parse(&format!("{}/a", server.uri())).unwrap();
        let r = Http::new().send(Request { browser: Some(Browser::Safari), ..Request::get(url) }).await.unwrap();
        assert_eq!((r.status, r.body.as_slice()), (200, b"b".as_slice()));
    }

    #[tokio::test]
    async fn send_refuses_local_files() {
        let err = Http::new().send(Request::get(Url::parse("file:///etc/passwd").unwrap())).await.err();
        assert!(matches!(err, Some(IptvError::Network(_))));
    }
}
