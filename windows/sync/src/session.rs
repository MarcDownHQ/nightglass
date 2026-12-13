use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, mpsc, watch};
use wyrmyon_link::{Channel, Code, Error, Host, Settings};

use crate::local::{Local, jumped};
use crate::protocol::{Chunk, Grid, HostState, MAIN, Message, StreamRef};

mod coop;
mod follower;
mod host;
mod restream;
mod streams;

pub use coop::Coop;
pub use restream::{Pool, Sink};
use follower::follow;
use host::accept;
use restream::MISSING_MAX;

pub const APPID: &str = "github.com/MarcDownHQ/nightglass/sync";
pub const APP: &str = "nightglass-sync-v2";
const WORDS: usize = 2;
/// A follower's wants not yet sent to the host, at most: past them, a want is dropped and its relay keeps fetching.
const WANTED_MAX: usize = 64;
/// How often the relay hears where this app's players are.
const PLAYHEADS_EVERY: Duration = Duration::from_secs(1);
/// How long a follower waits for a host on the code it typed: an expired code has none.
pub const JOIN_WAIT: Duration = Duration::from_secs(30);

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

/// The remote's predictive keypad needs the host's two position-specific dictionaries.
/// Use Wyrmyon's completions locally. Neither the number nor partial guesses go to the relay.
pub fn code_words() -> [Vec<String>; WORDS] {
    std::array::from_fn(|i| {
        let prefix = format!("1-{}", "word-".repeat(i));
        wyrmyon_wormhole::code::completions(&prefix, WORDS)
            .into_iter()
            .map(|code| code[prefix.len()..].trim_end_matches('-').to_owned())
            .collect()
    })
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

/// `m`, still usable after a thread panicked holding it.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sends each of `messages` in turn: false once the channel failed.
async fn send_all(channel: &Channel, messages: impl IntoIterator<Item = Message>) -> bool {
    for message in messages {
        if channel.send(&message.encode()).await.is_err() {
            return false;
        }
    }
    true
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
    /// What this member's relay keeps of the views it plays itself, for coop repair; None keeps nothing.
    coop: Option<Arc<dyn Coop>>,
    side: Side,
}

/// What the page tells one role of session only.
enum Side {
    /// What the host passes on, None while it passes nothing on, and what its followers keep (boxed: far larger than
    /// a follower's side).
    Host { pool: Mutex<Option<Arc<dyn Pool>>>, hub: Box<Mutex<coop::Hub>> },
    /// The host's views the follower cannot open, and the chunks its relay wants of the others, by its own view.
    Follower { missing: watch::Sender<Vec<String>>, wants: mpsc::Sender<(String, Chunk)> },
}

impl Shared {
    fn new(side: Side, coop: Option<Arc<dyn Coop>>, on_status: OnStatus) -> Arc<Self> {
        let status = match side {
            Side::Host { .. } => Status::new(Role::Host, State::Hosting),
            Side::Follower { .. } => Status::new(Role::Follower, State::Waiting),
        };
        Arc::new(Self {
            epoch: Instant::now(),
            local: watch::Sender::new(LocalSide::default()),
            desynced: watch::Sender::new(false),
            stop: watch::Sender::new(false),
            renew: Notify::new(),
            status: Mutex::new(status),
            on_status,
            coop,
            side,
        })
    }

    fn pool(&self) -> Option<Arc<dyn Pool>> {
        match &self.side {
            Side::Host { pool, .. } => lock(pool).clone(),
            Side::Follower { .. } => None,
        }
    }

    fn coop(&self) -> Option<&dyn Coop> {
        self.coop.as_deref()
    }

    /// Tells the relay where each of this app's players is.
    fn playheads(&self) {
        let Some(coop) = self.coop() else { return };
        let now = self.now();
        let side = self.local.borrow();
        for view in &side.views {
            if let Some(at) = side.playing(&view.id).absolute_at(now, 1.0) {
                coop.playhead(&view.id, at);
            }
        }
    }

    fn now(&self) -> i64 {
        i64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut status = lock(&self.status);
        let before = status.clone();
        change(&mut status);
        if *status != before {
            (self.on_status)(&status);
        }
    }

    fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    async fn stopped(&self) {
        let _ = self.stop.subscribe().wait_for(|stop| *stop).await;
    }
}

/// Tells the relay where each of this app's players is, whoever follows, until the session stops.
async fn playheads(shared: Arc<Shared>) {
    if shared.coop.is_none() {
        return;
    }
    let mut every = tokio::time::interval(PLAYHEADS_EVERY);
    loop {
        tokio::select! {
            _ = every.tick() => shared.playheads(),
            () = shared.stopped() => return,
        }
    }
}

/// One sync session, hosting or following. Dropping it does not stop it: `stop` does.
pub struct Session {
    shared: Arc<Shared>,
}

impl Session {
    /// Shares a new code and lets followers in until stopped, passing on what `pool` keeps (see `share`), the members
    /// repairing what their relays lack from what `coop` and theirs keep. Needs a Tokio runtime.
    pub fn host(settings: Settings, pool: Option<Arc<dyn Pool>>, coop: Option<Arc<dyn Coop>>, on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static) -> Self {
        let hub = Box::new(Mutex::new(coop::Hub::new(coop.clone())));
        let shared = Shared::new(Side::Host { pool: Mutex::new(pool), hub }, coop, Box::new(on_status));
        let host = Host::new(settings.clone(), WORDS);
        shared.update(|s| s.code = Some(host.code().to_string()));
        tokio::spawn(accept(shared.clone(), settings, host));
        tokio::spawn(playheads(shared.clone()));
        Self { shared }
    }

    /// Joins the host of `code`; the player then follows it until stopped, the views the host passes on go to `sink`,
    /// and what `coop` keeps repairs the others.
    pub async fn join(
        settings: Settings,
        code: &str,
        player: impl Player,
        sink: Arc<dyn Sink>,
        coop: Option<Arc<dyn Coop>>,
        on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static,
    ) -> Result<Self, JoinError> {
        Self::join_within(settings, code, JOIN_WAIT, player, sink, coop, on_status).await
    }

    /// `join`, giving up after `wait` without a host.
    pub async fn join_within(
        settings: Settings,
        code: &str,
        wait: Duration,
        player: impl Player,
        sink: Arc<dyn Sink>,
        coop: Option<Arc<dyn Coop>>,
        on_status: impl Fn(&Status) + Send + std::marker::Sync + 'static,
    ) -> Result<Self, JoinError> {
        let code = parse_code(code)?;
        let joined = tokio::time::timeout(wait, wyrmyon_link::join(&settings, code)).await.map_err(|_| JoinError::NoHost)?;
        let channel = joined.map_err(|e| match e {
            e if guessed(&e) => JoinError::WrongCode,
            Error::OtherApp(_) | Error::Refused(_) => JoinError::OtherApp,
            e => JoinError::Network(e.to_string()),
        })?;
        let missing = watch::Sender::new(Vec::new());
        let told = missing.subscribe();
        let (wants, wanted) = mpsc::channel(WANTED_MAX);
        let shared = Shared::new(Side::Follower { missing, wants }, coop, Box::new(on_status));
        tokio::spawn(follow(shared.clone(), channel, player, sink, told, wanted));
        tokio::spawn(playheads(shared.clone()));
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
        if let Side::Host { pool: shared, .. } = &self.shared.side {
            *lock(shared) = pool;
        }
    }

    /// The relay could not fetch `chunk` of this app's `view` in time: the group is asked for it, and the first to
    /// answer sends it back through `Coop::repaired`.
    pub fn want(&self, view: &str, chunk: Chunk) {
        match &self.shared.side {
            Side::Host { hub, .. } => lock(hub).want_own(view, chunk, Instant::now()),
            Side::Follower { wants, .. } => {
                let _ = wants.try_send((view.to_owned(), chunk));
            }
        }
    }

    /// A follower: the host's views it cannot open itself, which the host may pass on.
    pub fn missing(&self, mut views: Vec<String>) {
        let Side::Follower { missing, .. } = &self.shared.side else { return };
        views.truncate(MISSING_MAX);
        missing.send_if_modified(|missing| {
            let changed = *missing != views;
            *missing = views;
            changed
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follower_s_wants_past_what_waits_to_be_sent_are_dropped() {
        let (wants, mut wanted) = mpsc::channel(WANTED_MAX);
        let session = Session { shared: Shared::new(Side::Follower { missing: watch::Sender::new(Vec::new()), wants }, None, Box::new(|_| {})) };
        for id in 0..=WANTED_MAX {
            session.want(MAIN, Chunk { id: i64::try_from(id).unwrap(), duration: 2_000 });
        }
        let mut sent = Vec::new();
        while let Ok((view, chunk)) = wanted.try_recv() {
            sent.push((view, chunk.id));
        }
        assert_eq!(sent.len(), WANTED_MAX);
        assert_eq!(sent.last(), Some(&(MAIN.to_owned(), i64::try_from(WANTED_MAX).unwrap() - 1)), "the newest dropped");
    }

    #[test]
    fn keypad_words_match_the_host_in_order() {
        let [first, second] = code_words();
        assert!(first.iter().any(|w| w == "guitarist"));
        assert!(second.iter().any(|w| w == "revenge"));
        let code = Code::reusable(WORDS).to_string();
        let mut parts = code.split('-');
        assert_eq!(parts.next().unwrap().len(), 7);
        for list in [first, second] {
            assert_eq!(list.len(), 256);
            assert!(list.contains(&parts.next().unwrap().to_string()));
            assert!(list.iter().all(|w| w.bytes().all(|b| b.is_ascii_lowercase())));
        }
    }

    #[test]
    fn a_code_is_typed_with_spaces_or_hyphens_in_any_case() {
        assert_eq!(parse_code("1234567-guitar-revenge").unwrap().to_string(), "1234567-guitar-revenge");
        assert_eq!(parse_code("  1234567 Guitar  REVENGE ").unwrap().to_string(), "1234567-guitar-revenge");
        assert_eq!(parse_code("7 - guitar - revenge").unwrap().to_string(), "7-guitar-revenge");
        assert!(matches!(parse_code("guitar revenge"), Err(JoinError::NotACode)));
        assert!(matches!(parse_code("1234567"), Err(JoinError::NotACode)));
        assert!(matches!(parse_code(""), Err(JoinError::NotACode)));
    }
}
