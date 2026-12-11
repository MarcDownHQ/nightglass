//! The follower's side of a session: its players kept on the host's, the views the host passes on, and the chunks it
//! repairs with the others.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::Channel;

use super::coop::Member;
use super::restream::{Event, Restreamed, Sink};
use super::streams::{ARRIVED_MAX, incoming, upload};
use super::{LocalView, Player, Reason, Shared, Shown, State, send_all, wall_ms};
use crate::chunk::{Flow, Framed};
use crate::clock::ClockSync;
use crate::follow::{Action, Follower, Sync};
use crate::protocol::{Chunk, HAVE_MAX, HostState, Message, View};

const PING_EVERY: Duration = Duration::from_secs(2);
/// Chunks a follower lends at the same time, at most: past them, what the host asks is dropped.
const LENDS_MAX: usize = 8;

/// A follower's players kept on the host's views, one controller per player that follows one.
struct Following<P> {
    player: P,
    controllers: HashMap<String, Follower>,
    clock: ClockSync,
    host: Option<HostState>,
    restream: Restreamed,
    sink: Arc<dyn Sink>,
    member: Member,
    /// The chunks the host asked this follower to lend, to send back on streams of their own.
    lending: Vec<(String, i64, Bytes)>,
}

impl<P: Player> Following<P> {
    fn deliver(&self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            event.to(&*self.sink);
        }
    }

    /// One message from the host: what to answer, and whether the players move.
    fn heard(&mut self, message: Message, shared: &Shared) -> (Vec<Message>, bool) {
        match message {
            Message::State(state) => {
                if !state.plausible(self.clock.host_now(shared.now()), wall_ms()) {
                    log::info!("sync: an implausible state from the host is dropped");
                    return (Vec::new(), false);
                }
                let ended = self.restream.host(&state);
                self.deliver(ended);
                self.host = Some(state);
                (Vec::new(), true)
            }
            Message::Pong { sent, host, .. } => {
                self.clock.record(sent, host, shared.now());
                (Vec::new(), true)
            }
            Message::Restream { views } => {
                let ended = self.restream.offered(views, self.host.as_ref());
                self.deliver(ended);
                (Vec::new(), true)
            }
            Message::Have { view, chunks } => {
                let wants = self.restream.have(&view, &chunks).into_iter().map(|chunk| Message::Want { view: view.clone(), chunk }).collect();
                (wants, false)
            }
            Message::Lend { view, chunk } => {
                if let Some(body) = self.lend(shared, &view, chunk) {
                    self.lending.push((view, chunk, body));
                }
                (Vec::new(), false)
            }
            _ => (Vec::new(), false),
        }
    }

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

    /// The host's view the app's `local` view plays itself.
    fn played(&self, shared: &Shared, local: &str) -> Option<String> {
        let side = shared.local.borrow();
        let view = side.views.iter().find(|v| v.id == local && !v.restream)?;
        Some(self.host.as_ref()?.view(view.follows()).filter(|h| self.shows(view, h))?.id.clone())
    }

    /// The app's `local` view wants `chunk`: the `Lacks` to send the host.
    fn want(&mut self, shared: &Shared, local: String, chunk: Chunk) -> Option<Message> {
        let view = self.played(shared, &local)?;
        self.member.ask(view, local, chunk, Instant::now())
    }

    /// A chunk of the host's `view` the host asks for, from the app's view that keeps it.
    fn lend(&self, shared: &Shared, view: &str, chunk: i64) -> Option<Bytes> {
        shared.coop()?.chunk(self.member.keeper(view)?, chunk)
    }

    /// A chunk the host sent: to the sink when it passes the view on, else into the relay of the app's view that
    /// wanted it.
    fn arrived(&mut self, shared: &Shared, framed: Framed) {
        match framed.flow {
            Flow::Restream => self.deliver(self.restream.arrived(framed)),
            Flow::Repair => {
                if let (Some((local, chunk)), Some(coop)) = (self.member.answered(&framed), shared.coop()) {
                    coop.repaired(&local, chunk, framed.body);
                }
            }
        }
    }

    /// What its relay keeps of the host's views it plays itself, for the host to know: each change once, an empty list
    /// for a view no longer kept.
    fn announce(&mut self, shared: &Shared) -> Vec<Message> {
        let mut kept: HashMap<String, (String, Vec<Chunk>)> = HashMap::new();
        if let (Some(coop), Some(host)) = (shared.coop(), &self.host) {
            let side = shared.local.borrow();
            for view in side.views.iter().filter(|v| !v.restream) {
                let Some(theirs) = host.view(view.follows()).filter(|h| self.shows(view, h)) else { continue };
                if let Some(mut chunks) = coop.chunks(&view.id).filter(|c| !c.is_empty()) {
                    chunks.drain(..chunks.len().saturating_sub(HAVE_MAX));
                    kept.insert(theirs.id.clone(), (view.id.clone(), chunks));
                }
            }
        }
        let mut out = self.member.announce(kept);
        if let Some(coop) = shared.coop() {
            out.extend(self.member.prints(coop));
        }
        out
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

/// `missing`: the host's views this follower cannot open, as the page tells them.
/// `wanted`: the chunks the app's relay wants of the group, by its own view.
pub(super) async fn follow(
    shared: Arc<Shared>,
    channel: Channel,
    player: impl Player,
    sink: Arc<dyn Sink>,
    mut missing: watch::Receiver<Vec<String>>,
    mut wanted: mpsc::Receiver<(String, Chunk)>,
) {
    let channel = Arc::new(channel);
    let mut following = Following { player, controllers: HashMap::new(), clock: ClockSync::default(), host: None, restream: Restreamed::default(), sink, member: Member::default(), lending: Vec::new() };
    let mut local = shared.local.subscribe();
    let mut desynced = shared.desynced.subscribe();
    missing.mark_changed();
    let mut ping = interval(PING_EVERY);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut id = 0u32;
    let (arrive, mut arrived) = mpsc::channel(ARRIVED_MAX);
    let reading = tokio::spawn(incoming(channel.clone(), ARRIVED_MAX, |_| true, arrive));
    let mut uploads = JoinSet::new();
    let lent = Arc::new(AtomicU64::new(0));
    let reason = loop {
        let moved = tokio::select! {
            _ = ping.tick() => {
                id = id.wrapping_add(1);
                let ping = Message::Ping { id, sent: shared.now() };
                if !send_all(&channel, std::iter::once(ping).chain(following.announce(&shared))).await {
                    break Some(Reason::ConnectionLost);
                }
                false
            }
            Ok(()) = missing.changed() => {
                let views = missing.borrow_and_update().clone();
                if channel.send(&Message::Missing { views }.encode()).await.is_err() {
                    break Some(Reason::ConnectionLost);
                }
                false
            }
            received = channel.receive() => match received {
                Ok(Some(bytes)) => {
                    let Some(message) = Message::decode(&bytes) else { continue };
                    let (answers, moved) = following.heard(message, &shared);
                    for (view, chunk, body) in following.lending.drain(..) {
                        if uploads.len() < LENDS_MAX && following.member.lend(&view, chunk) {
                            uploads.spawn(upload(channel.clone(), Flow::Repair, view, chunk, body, lent.clone()));
                        }
                    }
                    if !send_all(&channel, answers).await {
                        break Some(Reason::ConnectionLost);
                    }
                    moved
                }
                Ok(None) => break Some(Reason::HostLeft),
                Err(_) => break Some(Reason::ConnectionLost),
            },
            Some(framed) = arrived.recv() => {
                following.arrived(&shared, framed);
                false
            }
            Some((local, chunk)) = wanted.recv() => {
                if let Some(want) = following.want(&shared, local, chunk)
                    && channel.send(&want.encode()).await.is_err()
                {
                    break Some(Reason::ConnectionLost);
                }
                false
            }
            Some(_) = uploads.join_next(), if !uploads.is_empty() => false,
            Ok(()) = local.changed() => true,
            Ok(()) = desynced.changed() => true,
            () = shared.stopped() => break None,
        };
        if moved {
            following.step(&shared);
        }
    };
    uploads.shutdown().await;
    reading.abort();
    let _ = reading.await;
    following.release(&[]);
    let ended = following.restream.end();
    following.deliver(ended);
    shared.update(|s| {
        s.state = State::Ended;
        s.reason = reason;
        s.restreamed = Vec::new();
    });
    let Ok(channel) = Arc::try_unwrap(channel) else { return };
    if reason.is_none() {
        channel.close().await;
    } else {
        channel.abort().await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use bytes::Bytes;

    use super::*;
    use crate::chunk::Framed;
    use crate::protocol::{Chunk, MAIN, StreamRef};
    use crate::session::{Coop, Pool, Side};

    struct Still;

    impl Player for Still {
        fn seek(&self, _: &str, _: i64) {}
        fn speed(&self, _: &str, _: f64) {}
        fn pause(&self, _: &str, _: bool) {}
    }

    #[derive(Default)]
    struct Heard(Mutex<Vec<String>>);

    impl Sink for Heard {
        fn chunk(&self, view: &str, chunk: Chunk, _: Bytes) {
            self.0.lock().unwrap().push(format!("{view} {}", chunk.id));
        }

        fn ended(&self, view: &str) {
            self.0.lock().unwrap().push(format!("{view} ended"));
        }
    }

    #[test]
    fn the_host_s_views_and_clock_move_the_players_and_what_it_keeps_is_asked_for() {
        let shared = Shared::new(Side::Follower { missing: watch::Sender::new(Vec::new()), wants: mpsc::channel(1).0 }, None, Box::new(|_| {}));
        let heard = Arc::new(Heard::default());
        let mut following = Following { player: Still, controllers: HashMap::new(), clock: ClockSync::default(), host: None, restream: Restreamed::default(), sink: heard.clone(), member: Member::default(), lending: Vec::new() };
        assert_eq!(following.heard(Message::Restream { views: vec![MAIN.into()] }, &shared), (Vec::new(), true));
        let have = Message::Have { view: MAIN.into(), chunks: vec![Chunk { id: 0, duration: 2_000 }] };
        assert_eq!(following.heard(have, &shared), (vec![Message::Want { view: MAIN.into(), chunk: 0 }], false));
        following.arrived(&shared, Framed { flow: Flow::Restream, view: MAIN.into(), id: 0, body: Bytes::from_static(&[1]) });
        assert_eq!(following.heard(Message::Pong { id: 1, sent: 0, host: 0 }, &shared), (Vec::new(), true));
        assert_eq!(following.heard(Message::Want { view: MAIN.into(), chunk: 0 }, &shared), (Vec::new(), false), "a host's message");
        assert_eq!(following.heard(Message::Restream { views: Vec::new() }, &shared), (Vec::new(), true));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0", "main ended"]);
    }

    /// What the app's relay keeps of its `tile1`, which plays the host's main view itself: chunks 0 and 2 000, each
    /// printed as its id.
    #[derive(Default)]
    struct Kept {
        repaired: Mutex<Vec<(String, i64)>>,
    }

    impl Pool for Kept {
        fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
            (view == "tile1").then(|| vec![Chunk { id: 0, duration: 2_000 }, Chunk { id: 2_000, duration: 2_000 }])
        }

        fn chunk(&self, view: &str, id: i64) -> Option<Bytes> {
            (view == "tile1" && [0, 2_000].contains(&id)).then(|| Bytes::copy_from_slice(&id.to_be_bytes()))
        }
    }

    impl Coop for Kept {
        fn repaired(&self, view: &str, chunk: Chunk, _: Bytes) {
            self.repaired.lock().unwrap().push((view.to_owned(), chunk.id));
        }

        fn playhead(&self, _: &str, _: i64) {}

        fn print(&self, view: &str, id: i64) -> Option<u64> {
            self.chunk(view, id).map(|_| id.unsigned_abs())
        }
    }

    /// A follower whose `tile1` plays the host's main view itself and `tile2` through the host, its relay keeping `kept`.
    fn playing(kept: &Arc<Kept>, heard: &Arc<Heard>) -> (Arc<Shared>, Following<Still>) {
        let shared = Shared::new(Side::Follower { missing: watch::Sender::new(Vec::new()), wants: mpsc::channel(1).0 }, Some(kept.clone()), Box::new(|_| {}));
        let channel = Some(StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None });
        shared.local.send_modify(|side| {
            side.views = vec![
                LocalView { id: "tile1".into(), stream: channel.clone(), follows: Some(MAIN.into()), restream: false },
                LocalView { id: "tile2".into(), stream: None, follows: Some(MAIN.into()), restream: true },
            ];
        });
        let host = HostState { views: vec![View { id: MAIN.into(), stream: channel, position: None, paused: false }], main: Some(MAIN.into()), grid: None, at: 0 };
        let following = Following {
            player: Still,
            controllers: HashMap::new(),
            clock: ClockSync::default(),
            host: Some(host),
            restream: Restreamed::default(),
            sink: heard.clone(),
            member: Member::default(),
            lending: Vec::new(),
        };
        (shared, following)
    }

    #[test]
    fn a_chunk_its_relay_lacks_is_asked_by_the_host_s_view_for_a_view_it_plays_itself_only() {
        let kept = Arc::new(Kept::default());
        let (shared, mut following) = playing(&kept, &Arc::default());
        assert_eq!(following.played(&shared, "tile1").as_deref(), Some(MAIN));
        assert_eq!(following.want(&shared, "tile1".into(), Chunk { id: 4_000, duration: 2_000 }), Some(Message::Lacks { view: MAIN.into(), chunk: 4_000 }));
        assert_eq!(following.played(&shared, "tile2"), None, "played through the host");
        assert_eq!(following.want(&shared, "tile2".into(), Chunk { id: 4_000, duration: 2_000 }), None);
        assert_eq!(following.want(&shared, "tile9".into(), Chunk { id: 4_000, duration: 2_000 }), None, "not shown");
    }

    #[test]
    fn what_its_relay_keeps_is_told_once_and_lent_when_the_host_asks() {
        let kept = Arc::new(Kept::default());
        let (shared, mut following) = playing(&kept, &Arc::default());
        let chunks = vec![Chunk { id: 0, duration: 2_000 }, Chunk { id: 2_000, duration: 2_000 }];
        assert_eq!(following.announce(&shared), [Message::Keeps { view: MAIN.into(), chunks }, Message::Print { view: MAIN.into(), chunk: 2_000, hash: 2_000 }]);
        assert_eq!(following.announce(&shared), [], "nothing changed");
        assert_eq!(following.heard(Message::Lend { view: MAIN.into(), chunk: 2_000 }, &shared), (Vec::new(), false));
        assert_eq!(following.heard(Message::Lend { view: MAIN.into(), chunk: 6_000 }, &shared), (Vec::new(), false), "not kept");
        assert_eq!(following.heard(Message::Lend { view: "tile5".into(), chunk: 0 }, &shared), (Vec::new(), false), "not announced");
        assert_eq!(following.lending, [(MAIN.to_owned(), 2_000, Bytes::copy_from_slice(&2_000i64.to_be_bytes()))]);
    }

    #[test]
    fn a_chunk_from_the_host_goes_where_its_stream_says_even_for_a_view_also_passed_on() {
        let kept = Arc::new(Kept::default());
        let heard = Arc::new(Heard::default());
        let (shared, mut following) = playing(&kept, &heard);
        following.heard(Message::Restream { views: vec![MAIN.into()] }, &shared);
        following.heard(Message::Have { view: MAIN.into(), chunks: vec![Chunk { id: 4_000, duration: 2_000 }] }, &shared);
        following.want(&shared, "tile1".into(), Chunk { id: 4_000, duration: 2_000 });
        let framed = |flow| Framed { flow, view: MAIN.into(), id: 4_000, body: Bytes::from_static(&[1]) };
        following.arrived(&shared, framed(Flow::Repair));
        assert_eq!(*kept.repaired.lock().unwrap(), [("tile1".to_owned(), 4_000)]);
        assert!(heard.0.lock().unwrap().is_empty(), "not passed on");
        following.arrived(&shared, framed(Flow::Restream));
        assert_eq!(*heard.0.lock().unwrap(), ["main 4000"]);
        assert_eq!(kept.repaired.lock().unwrap().len(), 1, "not repaired");
        following.arrived(&shared, framed(Flow::Repair));
        assert_eq!(kept.repaired.lock().unwrap().len(), 1, "not wanted any more");
    }
}
