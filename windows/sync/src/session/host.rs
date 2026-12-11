//! The host's side of a session: it lets followers in, sends each its state, and passes on what it keeps.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::task::JoinSet;
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::{Channel, Error, Host, Settings};

use super::restream::{MISSING_MAX, Pool};
use super::{LocalSide, Reason, Shared, Upload, WORDS, guessed};
use crate::chunk::write_chunk;
use crate::protocol::{Chunk, HAVE_MAX, HostState, Message, View};

const STATE_EVERY: Duration = Duration::from_secs(1);
const ACCEPT_AGAIN: Duration = Duration::from_secs(2);
/// Chunks a host sends one follower at the same time, at most: the wants past them wait their turn.
const UPLOADS_MAX: usize = 8;
/// Wants a host keeps waiting for one follower, at most: past them, the oldest are dropped.
const QUEUED_MAX: usize = 256;

pub(super) async fn accept(shared: Arc<Shared>, settings: Settings, mut host: Host) {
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
async fn upload(channel: Arc<Channel>, view: String, id: i64, body: Bytes, uploaded: Arc<AtomicU64>) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::MAIN;

    struct Kept(HashMap<String, Vec<Chunk>>);

    impl Pool for Kept {
        fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
            self.0.get(view).cloned()
        }

        fn chunk(&self, _: &str, _: i64) -> Option<Bytes> {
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
}
