use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, watch};
use tokio::task::JoinSet;
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::{Channel, Code, Error, Host, Settings};

use crate::chunk::{Framed, read_chunk, write_chunk};
use crate::clock::ClockSync;
use crate::follow::{Action, Follower, Sync};
use crate::local::{Local, jumped};
use crate::protocol::{Chunk, Grid, HAVE_MAX, HostState, MAIN, Message, StreamRef, View};

pub const APPID: &str = "github.com/MarcDownHQ/nightglass/sync";
pub const APP: &str = "nightglass-sync-v2";
const WORDS: usize = 2;
const STATE_EVERY: Duration = Duration::from_secs(1);
const PING_EVERY: Duration = Duration::from_secs(2);
const ACCEPT_AGAIN: Duration = Duration::from_secs(2);
/// How long a follower waits for a host on the code it typed: an expired code has none.
pub const JOIN_WAIT: Duration = Duration::from_secs(30);
/// A follower's missing views the host hears of, at most.
const MISSING_MAX: usize = 16;
/// Chunks a host sends one follower at the same time, at most: the wants past them wait their turn.
const UPLOADS_MAX: usize = 8;
/// Wants a host keeps waiting for one follower, at most: past them, the oldest are dropped.
const QUEUED_MAX: usize = 256;
/// A follower starts a view passed on to it this far behind the newest chunk the host keeps.
const RESTREAM_FROM: i64 = 20_000;
/// Chunks a follower asks for at once, at most.
const WANTS_MAX: usize = 32;

/// The public wormhole mailbox for pairing, then iroh (direct, or n0's relays).
#[must_use]
pub fn settings() -> Settings {
    Settings::new(APPID, APP)
}

/// The follower's players, which the session moves: `view` is the id the page gave the player.
pub trait Player: Send + std::marker::Sync + 'static {
    /// To this time on the broadcaster's clock.
    fn seek(&self, view: &str, absolute: i64);
    fn speed(&self, view: &str, speed: f64);
    fn pause(&self, view: &str, paused: bool);
}

impl<P: Player> Player for Arc<P> {
    fn seek(&self, view: &str, absolute: i64) {
        (**self).seek(view, absolute);
    }

    fn speed(&self, view: &str, speed: f64) {
        (**self).speed(view, speed);
    }

    fn pause(&self, view: &str, paused: bool) {
        (**self).pause(view, paused);
    }
}

/// What a host passes on to the followers that cannot open a view themselves: the chunks its relay keeps of it.
pub trait Pool: Send + std::marker::Sync + 'static {
    /// The chunks kept of `view`, oldest first; None when it is not passed on (protected, not shareable, not relayed).
    fn chunks(&self, view: &str) -> Option<Vec<Chunk>>;
    fn chunk(&self, view: &str, id: i64) -> Option<Vec<u8>>;
}

/// Where a follower's chunks of the views the host passes on go: what its player opens them from.
pub trait Sink: Send + std::marker::Sync + 'static {
    fn chunk(&self, view: &str, chunk: Chunk, body: Vec<u8>);
    /// `view` is no longer passed on, or plays another channel: what came of it is dropped.
    fn ended(&self, view: &str);
}

/// One of the app's players as the page reports it: the main player (`MAIN`) or a multi-view tile (`tile(i)`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LocalView {
    pub id: String,
    /// Null when it plays no live channel.
    pub stream: Option<StreamRef>,
    /// A follower: the host's view it keeps to, when not the one with its own id.
    #[serde(default)]
    pub follows: Option<String>,
    /// A follower: it plays the host's view through the host, which passes it on.
    #[serde(default)]
    pub restream: bool,
}

impl LocalView {
    #[must_use]
    pub fn main(stream: Option<StreamRef>) -> Self {
        Self { id: MAIN.into(), stream, follows: None, restream: false }
    }

    fn follows(&self) -> &str {
        self.follows.as_deref().unwrap_or(&self.id)
    }
}

/// One view of the host, as a follower opens it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShownView {
    pub id: String,
    pub stream: Option<StreamRef>,
}

/// What the host shows, for a follower to open the same: its views in the grid's order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    pub views: Vec<ShownView>,
    /// The view with the sound.
    pub main: Option<String>,
    pub grid: Option<Grid>,
}

impl Shown {
    fn of(host: &HostState) -> Self {
        Self {
            views: host.views.iter().map(|v| ShownView { id: v.id.clone(), stream: v.stream.clone() }).collect(),
            main: host.main.clone(),
            grid: host.grid.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Host,
    Follower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The host shares its code and drives its followers.
    Hosting,
    /// A follower without the host's position yet, or not on the host's channel.
    Waiting,
    Following,
    /// A follower that paused, jumped or changed channel itself: connected, not moved.
    Desynced,
    OutOfReach,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// Someone tried a wrong code: this code no longer lets anyone in.
    CodeGuessed,
    /// The mailbox could not be reached; the host keeps trying.
    Unreachable,
    HostLeft,
    ConnectionLost,
}

/// What a host passes on to one follower.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Upload {
    /// Counts the followers in the order they joined, from 1.
    pub follower: u32,
    pub views: Vec<String>,
    /// Bytes per second over the last second.
    pub rate: u64,
}

/// What the page shows of the session.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub role: Role,
    pub state: State,
    /// The host's code to share, while it lets followers in.
    pub code: Option<String>,
    pub followers: usize,
    /// A host: the followers it passes views on to.
    pub uploads: Vec<Upload>,
    /// A follower: what the host shows, to open the same.
    pub host: Option<Shown>,
    /// A follower: the host's views it passes on to this one.
    pub restreamed: Vec<String>,
    pub reason: Option<Reason>,
}

impl Status {
    #[must_use]
    pub fn new(role: Role, state: State) -> Self {
        Self { role, state, code: None, followers: 0, uploads: Vec::new(), host: None, restreamed: Vec::new(), reason: None }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum JoinError {
    #[error("This is not a code.")]
    NotACode,
    #[error("Wrong code.")]
    WrongCode,
    #[error("Nobody is waiting with this code.")]
    NoHost,
    #[error("This code is not for stream sync.")]
    OtherApp,
    #[error("Could not connect: {0}")]
    Network(String),
}

/// A code as typed: words separated by spaces or hyphens, any case.
pub fn parse_code(typed: &str) -> Result<Code, JoinError> {
    let words: Vec<String> = typed.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    if words.len() < 2 || !words[0].chars().all(|c| c.is_ascii_digit()) {
        return Err(JoinError::NotACode);
    }
    words.join("-").parse().map_err(|_| JoinError::NotACode)
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn guessed(e: &Error) -> bool {
    use wyrmyon_wormhole::Error as W;
    matches!(e, Error::Wormhole(W::WrongCode | W::Tampered | W::Protocol(_)))
}

#[derive(Debug, Default)]
struct LocalSide {
    views: Vec<LocalView>,
    main: Option<String>,
    grid: Option<Grid>,
    /// Each player's events, by view id.
    players: HashMap<String, Local>,
    /// Counts the pauses, jumps, channel and layout changes: each is sent to the followers at once.
    changes: u64,
}

impl LocalSide {
    fn playing(&self, view: &str) -> crate::follow::Playing {
        self.players.get(view).map(Local::playing).unwrap_or_default()
    }
}

type OnStatus = Box<dyn Fn(&Status) + Send + std::marker::Sync>;

struct Shared {
    epoch: Instant,
    local: watch::Sender<LocalSide>,
    desynced: watch::Sender<bool>,
    stop: watch::Sender<bool>,
    renew: Notify,
    status: Mutex<Status>,
    on_status: OnStatus,
    /// A host: what it passes on, None while it passes nothing on.
    pool: Mutex<Option<Arc<dyn Pool>>>,
    /// A host: the followers that joined so far.
    joined: AtomicU32,
    /// A follower: the host's views it cannot open.
    missing: watch::Sender<Vec<String>>,
    /// A follower: where the chunks of the views passed on to it go.
    sink: Mutex<Option<Arc<dyn Sink>>>,
}

impl Shared {
    fn new(role: Role, state: State, on_status: OnStatus) -> Arc<Self> {
        Arc::new(Self {
            epoch: Instant::now(),
            local: watch::Sender::new(LocalSide::default()),
            desynced: watch::Sender::new(false),
            stop: watch::Sender::new(false),
            renew: Notify::new(),
            status: Mutex::new(Status::new(role, state)),
            on_status,
            pool: Mutex::new(None),
            joined: AtomicU32::new(0),
            missing: watch::Sender::new(Vec::new()),
            sink: Mutex::new(None),
        })
    }

    fn pool(&self) -> Option<Arc<dyn Pool>> {
        self.pool.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn sink(&self) -> Option<Arc<dyn Sink>> {
        self.sink.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn now(&self) -> i64 {
        i64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        let before = status.clone();
        change(&mut status);
        if *status != before {
            (self.on_status)(&status);
        }
    }

    fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn stopped(&self) {
        let _ = self.stop.subscribe().wait_for(|stop| *stop).await;
    }
}

/// One sync session, hosting or following. Dropping it does not stop it: `stop` does.
pub struct Session {
    shared: Arc<Shared>,
}

impl Session {
    /// Shares a new code and lets followers in until stopped. Needs a Tokio runtime.
    pub fn host(settings: Settings, on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static) -> Self {
        let shared = Shared::new(Role::Host, State::Hosting, Box::new(on_status));
        let host = Host::new(settings.clone(), WORDS);
        shared.update(|s| s.code = Some(host.code().to_string()));
        tokio::spawn(accept(shared.clone(), settings, host));
        Self { shared }
    }

    /// Joins the host of `code`; the player then follows it until stopped.
    pub async fn join(
        settings: Settings,
        code: &str,
        player: impl Player,
        on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static,
    ) -> Result<Self, JoinError> {
        Self::join_within(settings, code, JOIN_WAIT, player, on_status).await
    }

    /// `join`, giving up after `wait` without a host.
    pub async fn join_within(
        settings: Settings,
        code: &str,
        wait: Duration,
        player: impl Player,
        on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static,
    ) -> Result<Self, JoinError> {
        let code = parse_code(code)?;
        let joined = tokio::time::timeout(wait, wyrmyon_link::join(&settings, code)).await.map_err(|_| JoinError::NoHost)?;
        let channel = joined.map_err(|e| match e {
            e if guessed(&e) => JoinError::WrongCode,
            Error::OtherApp(_) | Error::Refused(_) => JoinError::OtherApp,
            e => JoinError::Network(e.to_string()),
        })?;
        let shared = Shared::new(Role::Follower, State::Waiting, Box::new(on_status));
        tokio::spawn(follow(shared.clone(), channel, player));
        Ok(Self { shared })
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.shared.status()
    }

    /// An event of one of the app's players (`mpv`, or Media3's in the same shape).
    pub fn event(&self, view: &str, event: &Value) {
        let now = self.shared.now();
        self.shared.local.send_modify(|side| {
            let local = side.players.entry(view.to_owned()).or_default();
            let before = local.playing();
            if local.event(event, now) {
                let after = local.playing();
                if before.paused != after.paused || jumped(&before, &after) {
                    side.changes += 1;
                }
            }
        });
    }

    /// What the app shows now: its players in the grid's order, the one with the sound, and the grid.
    pub fn views(&self, views: Vec<LocalView>, main: Option<String>, grid: Option<Grid>) {
        self.shared.local.send_modify(|side| {
            if side.views == views && side.main == main && side.grid == grid {
                return;
            }
            for view in &views {
                let before = side.views.iter().find(|v| v.id == view.id).map(|v| &v.stream);
                if before != Some(&view.stream)
                    && let Some(local) = side.players.get_mut(&view.id)
                {
                    local.forget();
                }
            }
            side.players.retain(|id, _| views.iter().any(|v| &v.id == id));
            side.views = views;
            side.main = main;
            side.grid = grid;
            side.changes += 1;
        });
    }

    /// The main player alone: what it plays, None for nothing live.
    pub fn stream(&self, stream: Option<StreamRef>) {
        self.views(vec![LocalView::main(stream)], Some(MAIN.into()), None);
    }

    /// A follower that acted on its own player stops being moved; `false` follows the host again.
    pub fn desync(&self, desynced: bool) {
        self.shared.desynced.send_replace(desynced);
    }

    /// A host passes on what `pool` keeps to the followers that cannot open a view; None passes nothing on.
    pub fn share(&self, pool: Option<Arc<dyn Pool>>) {
        *self.shared.pool.lock().unwrap_or_else(PoisonError::into_inner) = pool;
    }

    /// A follower: the host's views it cannot open itself, which the host may pass on.
    pub fn missing(&self, mut views: Vec<String>) {
        views.truncate(MISSING_MAX);
        self.shared.missing.send_if_modified(|missing| {
            let changed = *missing != views;
            *missing = views;
            changed
        });
    }

    /// A follower: where the chunks of the views the host passes on go.
    pub fn restream_into(&self, sink: Arc<dyn Sink>) {
        *self.shared.sink.lock().unwrap_or_else(PoisonError::into_inner) = Some(sink);
    }

    /// A host whose code was guessed at: a new code, the followers kept.
    pub fn renew_code(&self) {
        self.shared.renew.notify_one();
    }

    /// Ends the session: followers are told, a follower's player is back at normal speed.
    pub fn stop(&self) {
        self.shared.stop.send_replace(true);
    }
}

async fn accept(shared: Arc<Shared>, settings: Settings, mut host: Host) {
    loop {
        loop {
            let accepted = tokio::select! {
                accepted = host.accept() => accepted,
                () = shared.stopped() => return,
            };
            match accepted {
                Ok(channel) => {
                    shared.update(|s| s.reason = None);
                    tokio::spawn(serve(shared.clone(), channel));
                }
                Err(e) if guessed(&e) => {
                    log::warn!("sync: a wrong code was tried, this one is dropped: {e}");
                    shared.update(|s| {
                        s.code = None;
                        s.reason = Some(Reason::CodeGuessed);
                    });
                    break;
                }
                Err(e) => {
                    log::info!("sync: a follower could not join: {e}");
                    if matches!(e, Error::Wormhole(_)) {
                        shared.update(|s| s.reason = Some(Reason::Unreachable));
                    }
                    tokio::select! {
                        () = tokio::time::sleep(ACCEPT_AGAIN) => {}
                        () = shared.stopped() => return,
                    }
                }
            }
        }
        tokio::select! {
            () = shared.renew.notified() => {}
            () = shared.stopped() => return,
        }
        host = Host::new(settings.clone(), WORDS);
        let code = host.code().to_string();
        shared.update(|s| {
            s.code = Some(code);
            s.reason = None;
        });
    }
}

fn host_state(shared: &Shared, side: &LocalSide) -> HostState {
    let now = shared.now();
    let views = side
        .views
        .iter()
        .map(|v| {
            let playing = side.playing(&v.id);
            View { id: v.id.clone(), stream: v.stream.clone(), position: playing.absolute_at(now, 1.0), paused: playing.paused }
        })
        .collect();
    HostState { views, main: side.main.clone(), grid: side.grid.clone(), at: now }
}

/// What a host passes on to one follower.
#[derive(Default)]
struct Passing {
    missing: Vec<String>,
    offered: Vec<String>,
    /// The chunks last announced, by view.
    had: HashMap<String, Vec<Chunk>>,
}

impl Passing {
    /// What changed since the last look: the views passed on, then the chunks kept of each.
    fn look(&mut self, pool: Option<&dyn Pool>) -> Vec<Message> {
        let kept: Vec<(String, Vec<Chunk>)> = self.missing.iter().filter_map(|view| Some((view.clone(), pool?.chunks(view)?))).collect();
        let offered: Vec<String> = kept.iter().map(|(view, _)| view.clone()).collect();
        let mut out = Vec::new();
        if offered != self.offered {
            self.offered.clone_from(&offered);
            out.push(Message::Restream { views: offered });
        }
        self.had.retain(|view, _| self.offered.contains(view));
        for (view, mut chunks) in kept {
            chunks.drain(..chunks.len().saturating_sub(HAVE_MAX));
            if self.had.get(&view) != Some(&chunks) {
                self.had.insert(view.clone(), chunks.clone());
                out.push(Message::Have { view, chunks });
            }
        }
        out
    }
}

/// One chunk to a follower, on a stream of its own.
async fn upload(channel: Arc<Channel>, view: String, id: i64, body: Vec<u8>, uploaded: Arc<AtomicU64>) {
    let written = async {
        let mut stream = channel.open_stream().await.map_err(std::io::Error::other)?;
        write_chunk(&mut stream, &view, id, &body).await
    }
    .await;
    match written {
        Ok(()) => {
            uploaded.fetch_add(u64::try_from(body.len()).unwrap_or(u64::MAX), Ordering::Relaxed);
        }
        Err(e) => log::info!("sync: chunk {id} of {view} not sent: {e}"),
    }
}

fn report_upload(shared: &Shared, follower: u32, views: &[String], rate: u64) {
    shared.update(|s| {
        s.uploads.retain(|u| u.follower != follower);
        if !views.is_empty() || rate > 0 {
            s.uploads.push(Upload { follower, views: views.to_vec(), rate });
            s.uploads.sort_by_key(|u| u.follower);
        }
    });
}

async fn serve(shared: Arc<Shared>, channel: Channel) {
    let follower = shared.joined.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    shared.update(|s| s.followers += 1);
    let channel = Arc::new(channel);
    let mut local = shared.local.subscribe();
    let mut tick = interval(STATE_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut sent = None;
    let mut passing = Passing::default();
    let mut uploads = JoinSet::new();
    let mut queued: VecDeque<(String, i64)> = VecDeque::new();
    let uploaded = Arc::new(AtomicU64::new(0));
    let mut counted = (0u64, Instant::now());
    let closing = 'serving: loop {
        let (mut look, mut ticked) = (false, false);
        let state = tokio::select! {
            _ = tick.tick() => {
                (look, ticked) = (true, true);
                Some(local.borrow_and_update().changes)
            }
            Ok(()) = local.changed() => {
                let changes = local.borrow_and_update().changes;
                (sent != Some(changes)).then_some(changes)
            }
            received = channel.receive() => match received {
                Ok(Some(bytes)) => {
                    match Message::decode(&bytes) {
                        Some(Message::Ping { id, sent }) => {
                            let pong = Message::Pong { id, sent, host: shared.now() };
                            if channel.send(&pong.encode()).await.is_err() {
                                break false;
                            }
                        }
                        Some(Message::Missing { mut views }) => {
                            views.truncate(MISSING_MAX);
                            passing.missing = views;
                            look = true;
                        }
                        Some(Message::Want { view, chunk }) if passing.offered.contains(&view) => {
                            if queued.len() == QUEUED_MAX {
                                queued.pop_front();
                            }
                            queued.push_back((view, chunk));
                        }
                        _ => {}
                    }
                    None
                }
                Ok(None) => break true,
                Err(_) => break false,
            },
            Some(_) = uploads.join_next(), if !uploads.is_empty() => None,
            () = shared.stopped() => break true,
        };
        if let Some(changes) = state {
            let message = Message::State(host_state(&shared, &local.borrow()));
            if channel.send(&message.encode()).await.is_err() {
                break false;
            }
            sent = Some(changes);
        }
        while uploads.len() < UPLOADS_MAX
            && let Some((view, chunk)) = queued.pop_front()
        {
            if let Some(body) = passing.offered.contains(&view).then(|| shared.pool()).flatten().and_then(|p| p.chunk(&view, chunk)) {
                uploads.spawn(upload(channel.clone(), view, chunk, body, uploaded.clone()));
            }
        }
        if look {
            for message in passing.look(shared.pool().as_deref()) {
                if channel.send(&message.encode()).await.is_err() {
                    break 'serving false;
                }
            }
        }
        if ticked {
            let total = uploaded.load(Ordering::Relaxed);
            let elapsed = u64::try_from(counted.1.elapsed().as_millis()).unwrap_or(u64::MAX).max(1);
            let rate = total.saturating_sub(counted.0).saturating_mul(1000) / elapsed;
            counted = (total, Instant::now());
            report_upload(&shared, follower, &passing.offered, rate);
        }
    };
    uploads.shutdown().await;
    report_upload(&shared, follower, &[], 0);
    shared.update(|s| s.followers -= 1);
    if let Ok(channel) = Arc::try_unwrap(channel) {
        if closing {
            channel.close().await;
        } else {
            channel.abort().await;
        }
    }
}

/// The host's views passed on to a follower.
#[derive(Default)]
struct Restreamed {
    views: Vec<String>,
    /// The host's stream of each: another stream starts the view over.
    streams: HashMap<String, Option<StreamRef>>,
    /// The chunks the host keeps of each, by id.
    held: HashMap<String, BTreeMap<i64, Chunk>>,
    /// The chunks asked for, by view.
    asked: HashMap<String, BTreeSet<i64>>,
}

fn stream_of(host: Option<&HostState>, view: &str) -> Option<StreamRef> {
    host?.view(view)?.stream.clone()
}

impl Restreamed {
    /// The views passed on now: the others end.
    fn offered(&mut self, views: Vec<String>, host: Option<&HostState>, sink: Option<&dyn Sink>) {
        for gone in self.views.iter().filter(|v| !views.contains(v)) {
            if let Some(sink) = sink {
                sink.ended(gone);
            }
        }
        self.views = views;
        let views = &self.views;
        self.streams.retain(|v, _| views.contains(v));
        self.held.retain(|v, _| views.contains(v));
        self.asked.retain(|v, _| views.contains(v));
        if host.is_some() {
            for view in views {
                self.streams.entry(view.clone()).or_insert_with(|| stream_of(host, view));
            }
        }
    }

    /// The host's state: a view passed on that plays another stream than before starts over.
    fn host(&mut self, host: &HostState, sink: Option<&dyn Sink>) {
        for view in &self.views {
            let now = stream_of(Some(host), view);
            if self.streams.insert(view.clone(), now.clone()).is_some_and(|before| before != now) {
                self.held.remove(view);
                self.asked.remove(view);
                if let Some(sink) = sink {
                    sink.ended(view);
                }
            }
        }
    }

    /// What the host keeps of `view`: the chunks to ask for, oldest first.
    fn have(&mut self, view: &str, chunks: &[Chunk]) -> Vec<i64> {
        if !self.views.iter().any(|v| v == view) {
            return Vec::new();
        }
        let (Some(oldest), Some(newest)) = (chunks.iter().map(|c| c.id).min(), chunks.iter().map(|c| c.id).max()) else { return Vec::new() };
        let asked = self.asked.entry(view.to_owned()).or_default();
        asked.retain(|&id| id >= oldest);
        let from = asked.first().copied().unwrap_or(newest.saturating_sub(RESTREAM_FROM));
        let mut ids: Vec<i64> = chunks.iter().map(|c| c.id).filter(|id| *id >= from && !asked.contains(id)).collect();
        ids.sort_unstable();
        ids.truncate(WANTS_MAX);
        asked.extend(&ids);
        let held = self.held.entry(view.to_owned()).or_default();
        held.extend(chunks.iter().map(|c| (c.id, *c)));
        held.retain(|&id, _| id >= oldest);
        ids
    }

    /// A chunk's body: to the sink, when its view is still passed on.
    fn arrived(&self, framed: Framed, sink: Option<&dyn Sink>) {
        let Some(chunk) = self.held.get(&framed.view).and_then(|held| held.get(&framed.id)) else { return };
        if let Some(sink) = sink {
            sink.chunk(&framed.view, *chunk, framed.body);
        }
    }

    fn end(&mut self, sink: Option<&dyn Sink>) {
        self.offered(Vec::new(), None, sink);
    }
}

/// A follower's players kept on the host's views, one controller per player that follows one.
struct Following<P> {
    player: P,
    controllers: HashMap<String, Follower>,
    clock: ClockSync,
    host: Option<HostState>,
    restream: Restreamed,
}

impl<P: Player> Following<P> {
    fn apply(&self, view: &str, actions: impl IntoIterator<Item = Action>) {
        for action in actions {
            match action {
                Action::Seek(to) => self.player.seek(view, to),
                Action::Speed(speed) => self.player.speed(view, speed),
                Action::Pause(paused) => self.player.pause(view, paused),
            }
        }
    }

    /// Every controller but those of `keep` stops: its player back at normal speed.
    fn release(&mut self, keep: &[&str]) {
        let mut released = Vec::new();
        self.controllers.retain(|id, controller| {
            if keep.contains(&id.as_str()) {
                return true;
            }
            released.push((id.clone(), controller.release()));
            false
        });
        for (id, actions) in released {
            self.apply(&id, actions);
        }
    }

    /// Whether `local` shows the host's view `theirs`: the same stream, or the host passes it on.
    fn shows(&self, local: &LocalView, theirs: &View) -> bool {
        if local.restream {
            self.restream.views.contains(&theirs.id)
        } else {
            local.stream.is_some() && theirs.stream == local.stream
        }
    }

    /// One look at both sides: moves the players, says where they are.
    fn step(&mut self, shared: &Shared) {
        let now = shared.now();
        let desynced = *shared.desynced.borrow();
        let side = shared.local.borrow();
        let host_now = self.clock.host_now(now);
        let mut targets = Vec::new();
        if let (false, Some(host), Some(host_now)) = (desynced, self.host.as_ref(), host_now) {
            for view in &side.views {
                if let Some(theirs) = host.view(view.follows()).filter(|h| self.shows(view, h)) {
                    targets.push((view.id.clone(), host.position_at(theirs, host_now), theirs.paused, side.playing(&view.id)));
                }
            }
        }
        drop(side);
        self.release(&targets.iter().map(|(id, ..)| id.as_str()).collect::<Vec<_>>());
        let mut syncs = Vec::new();
        for (id, target, paused, playing) in targets {
            let (actions, sync) = self.controllers.entry(id.clone()).or_default().step(target, paused, &playing, now);
            self.apply(&id, actions);
            syncs.push(sync);
        }
        let state = if desynced {
            State::Desynced
        } else if syncs.is_empty() || syncs.contains(&Sync::Waiting) {
            State::Waiting
        } else if syncs.contains(&Sync::OutOfReach) {
            State::OutOfReach
        } else {
            State::Following
        };
        let shown = self.host.as_ref().map(Shown::of);
        let restreamed = self.restream.views.clone();
        shared.update(|s| {
            s.state = state;
            s.host = shown;
            s.restreamed = restreamed;
        });
    }
}

async fn follow(shared: Arc<Shared>, channel: Channel, player: impl Player) {
    let mut following = Following { player, controllers: HashMap::new(), clock: ClockSync::default(), host: None, restream: Restreamed::default() };
    let mut local = shared.local.subscribe();
    let mut desynced = shared.desynced.subscribe();
    let mut missing = shared.missing.subscribe();
    missing.mark_changed();
    let mut ping = interval(PING_EVERY);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut id = 0u32;
    let mut readers: JoinSet<std::io::Result<Framed>> = JoinSet::new();
    let reason = {
        let accepting = channel.accept_stream();
        tokio::pin!(accepting);
        let mut streams_open = true;
        'following: loop {
            tokio::select! {
                _ = ping.tick() => {
                    id = id.wrapping_add(1);
                    if channel.send(&Message::Ping { id, sent: shared.now() }.encode()).await.is_err() {
                        break Some(Reason::ConnectionLost);
                    }
                }
                Ok(()) = missing.changed() => {
                    let views = missing.borrow_and_update().clone();
                    if channel.send(&Message::Missing { views }.encode()).await.is_err() {
                        break Some(Reason::ConnectionLost);
                    }
                }
                received = channel.receive() => match received {
                    Ok(Some(bytes)) => match Message::decode(&bytes) {
                        Some(Message::State(state)) => {
                            if !state.plausible(following.clock.host_now(shared.now()), wall_ms()) {
                                log::info!("sync: an implausible state from the host is dropped");
                                continue;
                            }
                            following.restream.host(&state, shared.sink().as_deref());
                            following.host = Some(state);
                        }
                        Some(Message::Pong { sent, host, .. }) => following.clock.record(sent, host, shared.now()),
                        Some(Message::Restream { views }) => following.restream.offered(views, following.host.as_ref(), shared.sink().as_deref()),
                        Some(Message::Have { view, chunks }) => {
                            for chunk in following.restream.have(&view, &chunks) {
                                if channel.send(&Message::Want { view: view.clone(), chunk }.encode()).await.is_err() {
                                    break 'following Some(Reason::ConnectionLost);
                                }
                            }
                            continue;
                        }
                        _ => continue,
                    },
                    Ok(None) => break Some(Reason::HostLeft),
                    Err(_) => break Some(Reason::ConnectionLost),
                },
                accepted = &mut accepting, if streams_open => {
                    match accepted {
                        Ok(Some(mut stream)) => {
                            readers.spawn(async move { read_chunk(&mut stream).await });
                            accepting.set(channel.accept_stream());
                        }
                        Ok(None) | Err(_) => streams_open = false,
                    }
                    continue;
                }
                Some(read) = readers.join_next(), if !readers.is_empty() => {
                    match read {
                        Ok(Ok(framed)) => following.restream.arrived(framed, shared.sink().as_deref()),
                        Ok(Err(e)) => log::info!("sync: a chunk from the host was dropped: {e}"),
                        Err(_) => {}
                    }
                    continue;
                }
                Ok(()) = local.changed() => {}
                Ok(()) = desynced.changed() => {}
                () = shared.stopped() => break None,
            }
            following.step(&shared);
        }
    };
    readers.shutdown().await;
    following.release(&[]);
    following.restream.end(shared.sink().as_deref());
    shared.update(|s| {
        s.state = State::Ended;
        s.reason = reason;
        s.restreamed = Vec::new();
    });
    if reason.is_none() {
        channel.close().await;
    } else {
        channel.abort().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_typed_with_spaces_or_hyphens_in_any_case() {
        assert_eq!(parse_code("1234567-guitar-revenge").unwrap().to_string(), "1234567-guitar-revenge");
        assert_eq!(parse_code("  1234567 Guitar  REVENGE ").unwrap().to_string(), "1234567-guitar-revenge");
        assert_eq!(parse_code("7 - guitar - revenge").unwrap().to_string(), "7-guitar-revenge");
        assert!(matches!(parse_code("guitar revenge"), Err(JoinError::NotACode)));
        assert!(matches!(parse_code("1234567"), Err(JoinError::NotACode)));
        assert!(matches!(parse_code(""), Err(JoinError::NotACode)));
    }

    struct Kept(HashMap<String, Vec<Chunk>>);

    impl Pool for Kept {
        fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
            self.0.get(view).cloned()
        }

        fn chunk(&self, _: &str, _: i64) -> Option<Vec<u8>> {
            None
        }
    }

    fn chunks(ids: impl IntoIterator<Item = i64>) -> Vec<Chunk> {
        ids.into_iter().map(|id| Chunk { id, duration: 2_000 }).collect()
    }

    #[test]
    fn a_host_offers_only_the_missing_views_it_keeps_and_says_each_change_once() {
        let pool = Kept(HashMap::from([(MAIN.to_owned(), chunks([0, 2_000]))]));
        let mut passing = Passing { missing: vec![MAIN.into(), "tile1".into()], ..Passing::default() };
        assert_eq!(
            passing.look(Some(&pool)),
            [Message::Restream { views: vec![MAIN.into()] }, Message::Have { view: MAIN.into(), chunks: chunks([0, 2_000]) }]
        );
        assert_eq!(passing.look(Some(&pool)), []);
        assert_eq!(passing.look(None), [Message::Restream { views: Vec::new() }], "no pool, nothing passed on");
        assert!(passing.had.is_empty());
    }

    #[test]
    fn a_have_is_cut_to_the_newest_chunks() {
        let pool = Kept(HashMap::from([(MAIN.to_owned(), chunks((0..600).map(|i| i * 2_000)))]));
        let mut passing = Passing { missing: vec![MAIN.into()], ..Passing::default() };
        let Some(Message::Have { chunks, .. }) = passing.look(Some(&pool)).pop() else { panic!("no have") };
        assert_eq!(chunks.len(), HAVE_MAX);
        assert_eq!(chunks.last().map(|c| c.id), Some(599 * 2_000));
    }

    #[test]
    fn a_follower_asks_from_a_little_behind_the_newest_then_for_each_new_chunk() {
        let mut restream = Restreamed::default();
        assert_eq!(restream.have(MAIN, &chunks([0, 2_000])), Vec::<i64>::new(), "not passed on");
        restream.offered(vec![MAIN.into()], None, None);
        let held = chunks((0..30).map(|i| i * 2_000));
        assert_eq!(restream.have(MAIN, &held), (19..30).map(|i| i * 2_000).collect::<Vec<_>>());
        assert_eq!(restream.have(MAIN, &held), Vec::<i64>::new());
        assert_eq!(restream.have(MAIN, &chunks((1..31).map(|i| i * 2_000))), [60_000]);
    }

    #[derive(Default)]
    struct Heard(Mutex<Vec<String>>);

    impl Sink for Heard {
        fn chunk(&self, view: &str, chunk: Chunk, body: Vec<u8>) {
            self.0.lock().unwrap().push(format!("{view} {} {}", chunk.id, body.len()));
        }

        fn ended(&self, view: &str) {
            self.0.lock().unwrap().push(format!("{view} ended"));
        }
    }

    #[test]
    fn a_view_that_changes_channel_or_stops_being_passed_on_ends() {
        let heard = Heard::default();
        let view = |stream: Option<StreamRef>| View { id: MAIN.into(), stream, position: None, paused: false };
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = |stream| HostState { views: vec![view(stream)], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        restream.offered(vec![MAIN.into()], Some(&host(Some(tf1.clone()))), Some(&heard));
        restream.have(MAIN, &chunks([0]));
        restream.arrived(Framed { view: MAIN.into(), id: 0, body: vec![1, 2, 3] }, Some(&heard));
        restream.arrived(Framed { view: MAIN.into(), id: 7, body: vec![1] }, Some(&heard));
        restream.host(&host(Some(tf1)), Some(&heard));
        restream.host(&host(None), Some(&heard));
        assert!(restream.asked.is_empty());
        restream.end(Some(&heard));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0 3", "main ended", "main ended"]);
    }

    #[test]
    fn a_view_passed_on_before_the_host_s_first_state_keeps_going() {
        let heard = Heard::default();
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = HostState { views: vec![View { id: MAIN.into(), stream: Some(tf1), position: None, paused: false }], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        restream.offered(vec![MAIN.into()], None, Some(&heard));
        assert_eq!(restream.have(MAIN, &chunks([0])), [0]);
        restream.host(&host, Some(&heard));
        restream.arrived(Framed { view: MAIN.into(), id: 0, body: vec![1] }, Some(&heard));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0 1"]);
    }
}
