//! The follower's side of a session: its players kept on the host's, and the views the host passes on.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, watch};
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::Channel;

use super::restream::{Event, Restreamed, Sink};
use super::streams::{ARRIVED_MAX, incoming};
use super::{LocalView, Player, Reason, Shared, Shown, State, send_all, wall_ms};
use crate::clock::ClockSync;
use crate::follow::{Action, Follower, Sync};
use crate::protocol::{Chunk, HAVE_MAX, HostState, Message, View};

const PING_EVERY: Duration = Duration::from_secs(2);

/// A follower's players kept on the host's views, one controller per player that follows one.
struct Following<P> {
    player: P,
    controllers: HashMap<String, Follower>,
    clock: ClockSync,
    host: Option<HostState>,
    restream: Restreamed,
    sink: Arc<dyn Sink>,
    /// What this follower last told the host it keeps, by the host's view.
    announced: HashMap<String, Vec<Chunk>>,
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

    /// What its relay keeps of the host's views it plays itself, for the host to know: each change once, an empty list
    /// for a view no longer kept.
    fn announce(&mut self, shared: &Shared) -> Vec<Message> {
        let mut kept: HashMap<String, Vec<Chunk>> = HashMap::new();
        if let (Some(coop), Some(host)) = (shared.coop(), &self.host) {
            let side = shared.local.borrow();
            for view in side.views.iter().filter(|v| !v.restream) {
                let Some(theirs) = host.view(view.follows()).filter(|h| self.shows(view, h)) else { continue };
                if let Some(mut chunks) = coop.chunks(&view.id).filter(|c| !c.is_empty()) {
                    chunks.drain(..chunks.len().saturating_sub(HAVE_MAX));
                    kept.insert(theirs.id.clone(), chunks);
                }
            }
        }
        let mut out: Vec<Message> = self.announced.keys().filter(|v| !kept.contains_key(*v)).map(|view| Message::Have { view: view.clone(), chunks: Vec::new() }).collect();
        for (view, chunks) in &kept {
            if self.announced.get(view) != Some(chunks) {
                out.push(Message::Have { view: view.clone(), chunks: chunks.clone() });
            }
        }
        self.announced = kept;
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
pub(super) async fn follow(shared: Arc<Shared>, channel: Channel, player: impl Player, sink: Arc<dyn Sink>, mut missing: watch::Receiver<Vec<String>>) {
    let channel = Arc::new(channel);
    let mut following = Following { player, controllers: HashMap::new(), clock: ClockSync::default(), host: None, restream: Restreamed::default(), sink, announced: HashMap::new() };
    let mut local = shared.local.subscribe();
    let mut desynced = shared.desynced.subscribe();
    missing.mark_changed();
    let mut ping = interval(PING_EVERY);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut id = 0u32;
    let (arrive, mut arrived) = mpsc::channel(ARRIVED_MAX);
    let reading = tokio::spawn(incoming(channel.clone(), arrive));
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
                    if !send_all(&channel, answers).await {
                        break Some(Reason::ConnectionLost);
                    }
                    moved
                }
                Ok(None) => break Some(Reason::HostLeft),
                Err(_) => break Some(Reason::ConnectionLost),
            },
            Some(framed) = arrived.recv() => {
                following.deliver(following.restream.arrived(framed));
                false
            }
            Ok(()) = local.changed() => true,
            Ok(()) = desynced.changed() => true,
            () = shared.stopped() => break None,
        };
        if moved {
            following.step(&shared);
        }
    };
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
    use crate::protocol::{Chunk, MAIN};
    use crate::session::Side;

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
        let shared = Shared::new(Side::Follower { missing: watch::Sender::new(Vec::new()) }, Box::new(|_| {}));
        let heard = Arc::new(Heard::default());
        let mut following = Following { player: Still, controllers: HashMap::new(), clock: ClockSync::default(), host: None, restream: Restreamed::default(), sink: heard.clone(), announced: HashMap::new() };
        assert_eq!(following.heard(Message::Restream { views: vec![MAIN.into()] }, &shared), (Vec::new(), true));
        let have = Message::Have { view: MAIN.into(), chunks: vec![Chunk { id: 0, duration: 2_000 }] };
        assert_eq!(following.heard(have, &shared), (vec![Message::Want { view: MAIN.into(), chunk: 0 }], false));
        following.deliver(following.restream.arrived(Framed { view: MAIN.into(), id: 0, body: Bytes::from_static(&[1]) }));
        assert_eq!(following.heard(Message::Pong { id: 1, sent: 0, host: 0 }, &shared), (Vec::new(), true));
        assert_eq!(following.heard(Message::Want { view: MAIN.into(), chunk: 0 }, &shared), (Vec::new(), false), "a host's message");
        assert_eq!(following.heard(Message::Restream { views: Vec::new() }, &shared), (Vec::new(), true));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0", "main ended"]);
    }
}
