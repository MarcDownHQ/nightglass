use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, watch};
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::{Channel, Code, Error, Host, Settings};

use crate::clock::ClockSync;
use crate::follow::{Action, Follower, Sync};
use crate::local::{Local, jumped};
use crate::protocol::{Grid, HostState, MAIN, Message, StreamRef, View};

pub const APPID: &str = "github.com/MarcDownHQ/nightglass/sync";
pub const APP: &str = "nightglass-sync-v2";
const WORDS: usize = 2;
const STATE_EVERY: Duration = Duration::from_secs(1);
const PING_EVERY: Duration = Duration::from_secs(2);
const ACCEPT_AGAIN: Duration = Duration::from_secs(2);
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
}

impl LocalView {
    #[must_use]
    pub fn main(stream: Option<StreamRef>) -> Self {
        Self { id: MAIN.into(), stream, follows: None }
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

/// What the page shows of the session.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub role: Role,
    pub state: State,
    /// The host's code to share, while it lets followers in.
    pub code: Option<String>,
    pub followers: usize,
    /// A follower: what the host shows, to open the same.
    pub host: Option<Shown>,
    pub reason: Option<Reason>,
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
}

impl Shared {
    fn new(role: Role, state: State, on_status: OnStatus) -> Arc<Self> {
        Arc::new(Self {
            epoch: Instant::now(),
            local: watch::Sender::new(LocalSide::default()),
            desynced: watch::Sender::new(false),
            stop: watch::Sender::new(false),
            renew: Notify::new(),
            status: Mutex::new(Status { role, state, code: None, followers: 0, host: None, reason: None }),
            on_status,
        })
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

async fn serve(shared: Arc<Shared>, channel: Channel) {
    shared.update(|s| s.followers += 1);
    let mut local = shared.local.subscribe();
    let mut tick = interval(STATE_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut sent = None;
    let closing = loop {
        let state = tokio::select! {
            _ = tick.tick() => Some(local.borrow_and_update().changes),
            Ok(()) = local.changed() => {
                let changes = local.borrow_and_update().changes;
                (sent != Some(changes)).then_some(changes)
            }
            received = channel.receive() => match received {
                Ok(Some(bytes)) => {
                    if let Some(Message::Ping { id, sent }) = Message::decode(&bytes) {
                        let pong = Message::Pong { id, sent, host: shared.now() };
                        if channel.send(&pong.encode()).await.is_err() {
                            break false;
                        }
                    }
                    None
                }
                Ok(None) => break true,
                Err(_) => break false,
            },
            () = shared.stopped() => break true,
        };
        if let Some(changes) = state {
            let message = Message::State(host_state(&shared, &local.borrow()));
            if channel.send(&message.encode()).await.is_err() {
                break false;
            }
            sent = Some(changes);
        }
    };
    shared.update(|s| s.followers -= 1);
    if closing {
        channel.close().await;
    } else {
        channel.abort().await;
    }
}

/// A follower's players kept on the host's views, one controller per player that follows one.
struct Following<P> {
    player: P,
    controllers: HashMap<String, Follower>,
    clock: ClockSync,
    host: Option<HostState>,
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

    /// One look at both sides: moves the players, says where they are.
    fn step(&mut self, shared: &Shared) {
        let now = shared.now();
        let desynced = *shared.desynced.borrow();
        let side = shared.local.borrow();
        let host_now = self.clock.host_now(now);
        let mut targets = Vec::new();
        if let (false, Some(host), Some(host_now)) = (desynced, self.host.as_ref(), host_now) {
            for view in side.views.iter().filter(|v| v.stream.is_some()) {
                if let Some(theirs) = host.view(view.follows()).filter(|h| h.stream == view.stream) {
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
        shared.update(|s| {
            s.state = state;
            s.host = shown;
        });
    }
}

async fn follow(shared: Arc<Shared>, channel: Channel, player: impl Player) {
    let mut following = Following { player, controllers: HashMap::new(), clock: ClockSync::default(), host: None };
    let mut local = shared.local.subscribe();
    let mut desynced = shared.desynced.subscribe();
    let mut ping = interval(PING_EVERY);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut id = 0u32;
    let reason = loop {
        tokio::select! {
            _ = ping.tick() => {
                id = id.wrapping_add(1);
                if channel.send(&Message::Ping { id, sent: shared.now() }.encode()).await.is_err() {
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
                        following.host = Some(state);
                    }
                    Some(Message::Pong { sent, host, .. }) => following.clock.record(sent, host, shared.now()),
                    _ => continue,
                },
                Ok(None) => break Some(Reason::HostLeft),
                Err(_) => break Some(Reason::ConnectionLost),
            },
            Ok(()) = local.changed() => {}
            Ok(()) = desynced.changed() => {}
            () = shared.stopped() => break None,
        }
        following.step(&shared);
    };
    following.release(&[]);
    shared.update(|s| {
        s.state = State::Ended;
        s.reason = reason;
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
}
