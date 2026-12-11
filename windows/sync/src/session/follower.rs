//! The follower's side of a session: its players kept on the host's, and the views the host passes on.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::Channel;

use super::restream::Restreamed;
use super::{LocalView, Player, Reason, Shared, Shown, State, wall_ms};
use crate::chunk::{Framed, read_chunk};
use crate::clock::ClockSync;
use crate::follow::{Action, Follower, Sync};
use crate::protocol::{HostState, Message, View};

const PING_EVERY: Duration = Duration::from_secs(2);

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

pub(super) async fn follow(shared: Arc<Shared>, channel: Channel, player: impl Player) {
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
