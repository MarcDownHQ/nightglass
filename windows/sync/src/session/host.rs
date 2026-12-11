//! The host's side of a session: it lets followers in, sends each its state, passes on what it keeps, and routes the
//! chunks its members repair with one another.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::{MissedTickBehavior, interval};
use wyrmyon_link::{Channel, Error, Host, Settings};

use super::restream::{MISSING_MAX, Pool};
use super::coop::Order;
use super::streams::{incoming, upload};
use super::{LocalSide, Reason, Shared, Upload, WORDS, guessed, send_all};
use crate::chunk::Framed;
use crate::protocol::{Chunk, HAVE_MAX, HostState, Message, View};

const STATE_EVERY: Duration = Duration::from_secs(1);
const ACCEPT_AGAIN: Duration = Duration::from_secs(2);
/// Chunks a host sends one follower at the same time, at most: the wants past them wait their turn.
const UPLOADS_MAX: usize = 8;
/// Wants a host keeps waiting for one follower, at most: past them, the oldest are dropped.
const QUEUED_MAX: usize = 256;
/// What the host's hub tells one follower's loop and it has not done yet, at most: past them, an order is dropped.
const ORDERS_MAX: usize = 64;
/// Chunks read from one follower and not yet passed on, at most: past them, the readers wait.
const ARRIVED_MAX: usize = 16;

pub(super) async fn accept(shared: Arc<Shared>, settings: Settings, mut host: Host) {
    let mut joined = 0u32;
    loop {
        loop {
            let accepted = tokio::select! {
                accepted = host.accept() => accepted,
                () = shared.stopped() => return,
            };
            match accepted {
                Ok(channel) => {
                    shared.update(|s| s.reason = None);
                    joined = joined.wrapping_add(1);
                    tokio::spawn(serve(shared.clone(), channel, joined));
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

/// The chunks one follower asked for: those waiting their turn, and the bytes sent so far.
struct Uploader {
    queued: VecDeque<(String, i64)>,
    /// The chunks sent already, while the pool keeps them: each is sent once.
    sent: HashSet<(String, i64)>,
    /// Bytes of the chunks sent whole, counted by the uploads themselves.
    uploaded: Arc<AtomicU64>,
    /// What `uploaded` was at the last rate, and when.
    counted: (u64, Instant),
}

impl Uploader {
    fn new(now: Instant) -> Self {
        Self { queued: VecDeque::new(), sent: HashSet::new(), uploaded: Arc::default(), counted: (0, now) }
    }

    /// A chunk asked for: one sent or waiting already is not asked again; past `QUEUED_MAX` waiting, the oldest want
    /// is dropped.
    fn want(&mut self, view: String, id: i64) {
        let want = (view, id);
        if self.sent.contains(&want) || self.queued.contains(&want) {
            return;
        }
        let (view, id) = want;
        if self.queued.len() == QUEUED_MAX {
            self.queued.pop_front();
        }
        self.queued.push_back((view, id));
    }

    /// The next chunks to send, at most `room`: a want of a view no longer passed on, or of a chunk `pool` no longer
    /// keeps, is dropped.
    fn next(&mut self, room: usize, offered: &[String], pool: Option<&dyn Pool>) -> Vec<(String, i64, Bytes)> {
        let mut sends = Vec::new();
        while sends.len() < room
            && let Some((view, id)) = self.queued.pop_front()
        {
            if let Some(body) = pool.filter(|_| offered.contains(&view)).and_then(|pool| pool.chunk(&view, id)) {
                self.sent.insert((view.clone(), id));
                sends.push((view, id, body));
            }
        }
        sends
    }

    /// The chunks sent that `had` no longer names are forgotten.
    fn forget(&mut self, had: &HashMap<String, Vec<Chunk>>) {
        self.sent.retain(|(view, id)| had.get(view).is_some_and(|chunks| chunks.iter().any(|c| c.id == *id)));
    }

    /// Bytes per second since the last rate.
    fn rate(&mut self, now: Instant) -> u64 {
        let total = self.uploaded.load(Ordering::Relaxed);
        let elapsed = u64::try_from(now.saturating_duration_since(self.counted.1).as_millis()).unwrap_or(u64::MAX).max(1);
        let rate = total.saturating_sub(self.counted.0).saturating_mul(1000) / elapsed;
        self.counted = (total, now);
        rate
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

/// What woke a host's loop for one follower.
enum Woke {
    Tick,
    /// What the host shows changed: this many changes so far.
    Changed(u64),
    Heard(Message),
    /// What the hub tells this follower's loop.
    Order(Order),
    /// A chunk the follower sent.
    Arrived(Framed),
    /// An upload done, or a message this version does not know.
    Idle,
    /// The follower left or the session ended (`true`: say goodbye), or the channel failed.
    Over(bool),
}

/// `follower` counts the followers in the order they joined.
async fn serve(shared: Arc<Shared>, channel: Channel, follower: u32) {
    shared.update(|s| s.followers += 1);
    let channel = Arc::new(channel);
    let mut local = shared.local.subscribe();
    let mut tick = interval(STATE_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut sent = None;
    let mut passing = Passing::default();
    let mut uploads = JoinSet::new();
    let mut uploader = Uploader::new(Instant::now());
    let repairs = Arc::new(AtomicU64::new(0));
    let (order, mut orders) = mpsc::channel(ORDERS_MAX);
    if let Some(mut hub) = shared.hub() {
        hub.joined(follower, order);
    }
    let (arrive, mut arrived) = mpsc::channel(ARRIVED_MAX);
    let reading = tokio::spawn(incoming(channel.clone(), arrive));
    let closing = loop {
        let woke = tokio::select! {
            _ = tick.tick() => Woke::Tick,
            Ok(()) = local.changed() => Woke::Changed(local.borrow_and_update().changes),
            received = channel.receive() => match received {
                Ok(Some(bytes)) => match Message::decode(&bytes) {
                    Some(message) => Woke::Heard(message),
                    None => Woke::Idle,
                },
                Ok(None) => Woke::Over(true),
                Err(_) => Woke::Over(false),
            },
            Some(order) = orders.recv() => Woke::Order(order),
            Some(framed) = arrived.recv() => Woke::Arrived(framed),
            Some(_) = uploads.join_next(), if !uploads.is_empty() => Woke::Idle,
            () = shared.stopped() => Woke::Over(true),
        };
        let mut out = Vec::new();
        match woke {
            Woke::Over(closing) => break closing,
            Woke::Tick => {
                let changes = local.borrow_and_update().changes;
                out.push(Message::State(host_state(&shared, &local.borrow())));
                sent = Some(changes);
                out.extend(passing.look(shared.pool().as_deref()));
                uploader.forget(&passing.had);
                report_upload(&shared, follower, &passing.offered, uploader.rate(Instant::now()));
                shared.playheads();
            }
            Woke::Changed(changes) if sent != Some(changes) => {
                out.push(Message::State(host_state(&shared, &local.borrow())));
                sent = Some(changes);
            }
            Woke::Changed(_) | Woke::Idle => {}
            Woke::Heard(Message::Ping { id, sent }) => out.push(Message::Pong { id, sent, host: shared.now() }),
            Woke::Heard(Message::Missing { mut views }) => {
                views.truncate(MISSING_MAX);
                passing.missing = views;
                out.extend(passing.look(shared.pool().as_deref()));
                uploader.forget(&passing.had);
            }
            Woke::Heard(Message::Want { view, chunk }) if passing.offered.contains(&view) => uploader.want(view, chunk),
            Woke::Heard(Message::Want { view, chunk }) => {
                let coop = shared.coop();
                let body = shared.hub().and_then(|mut hub| hub.want(follower, &view, Chunk { id: chunk, duration: 0 }, coop.as_deref(), Instant::now()));
                if let Some(body) = body {
                    uploads.spawn(upload(channel.clone(), view, chunk, body, repairs.clone()));
                }
            }
            Woke::Order(Order::Ask { view, chunk }) => out.push(Message::Want { view, chunk }),
            Woke::Order(Order::Send { view, chunk, body }) => {
                uploads.spawn(upload(channel.clone(), view, chunk, body, repairs.clone()));
            }
            Woke::Arrived(framed) => {
                let coop = shared.coop();
                if let Some(mut hub) = shared.hub() {
                    hub.arrived(&framed.view, framed.id, &framed.body, coop.as_deref());
                }
            }
            Woke::Heard(Message::Print { view, chunk, hash }) => {
                if let Some(mut hub) = shared.hub() {
                    hub.print(follower, &view, chunk, hash);
                }
            }
            Woke::Heard(Message::Have { view, chunks }) => {
                if let Some(mut hub) = shared.hub() {
                    hub.have(follower, view, &chunks);
                }
            }
            Woke::Heard(_) => {}
        }
        if !send_all(&channel, out).await {
            break false;
        }
        for (view, id, body) in uploader.next(UPLOADS_MAX.saturating_sub(uploads.len()), &passing.offered, shared.pool().as_deref()) {
            uploads.spawn(upload(channel.clone(), view, id, body, uploader.uploaded.clone()));
        }
    };
    uploads.shutdown().await;
    reading.abort();
    let _ = reading.await;
    if let Some(mut hub) = shared.hub() {
        hub.left(follower);
    }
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

        fn chunk(&self, view: &str, id: i64) -> Option<Bytes> {
            self.0.get(view)?.iter().any(|c| c.id == id).then(|| Bytes::copy_from_slice(&id.to_be_bytes()))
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

    fn ids(sends: &[(String, i64, Bytes)]) -> Vec<i64> {
        sends.iter().map(|(_, id, _)| *id).collect()
    }

    #[test]
    fn an_uploader_sends_at_most_the_room_left_oldest_want_first() {
        let pool = Kept(HashMap::from([(MAIN.to_owned(), chunks((0..20).map(|i| i * 2_000)))]));
        let offered = [MAIN.to_owned()];
        let mut uploader = Uploader::new(Instant::now());
        for i in 0..20 {
            uploader.want(MAIN.into(), i * 2_000);
        }
        let first = uploader.next(UPLOADS_MAX, &offered, Some(&pool));
        assert_eq!(ids(&first), (0..8).map(|i| i * 2_000).collect::<Vec<_>>());
        assert_eq!(first[0].2, Bytes::copy_from_slice(&0i64.to_be_bytes()));
        assert_eq!(ids(&uploader.next(3, &offered, Some(&pool))), [16_000, 18_000, 20_000]);
        assert!(uploader.next(0, &offered, Some(&pool)).is_empty(), "no room, nothing sent");
        assert_eq!(uploader.queued.len(), 9);
    }

    #[test]
    fn an_uploader_drops_the_oldest_wants_past_what_it_keeps() {
        let mut uploader = Uploader::new(Instant::now());
        for i in 0..QUEUED_MAX + 2 {
            uploader.want(MAIN.into(), i64::try_from(i).unwrap());
        }
        assert_eq!(uploader.queued.len(), QUEUED_MAX);
        assert_eq!(uploader.queued.front(), Some(&(MAIN.to_owned(), 2)));
    }

    #[test]
    fn an_uploader_drops_a_want_it_can_no_longer_answer() {
        let pool = Kept(HashMap::from([(MAIN.to_owned(), chunks([0, 2_000])), ("tile1".to_owned(), chunks([0]))]));
        let mut uploader = Uploader::new(Instant::now());
        uploader.want("tile1".into(), 0);
        uploader.want(MAIN.into(), 4_000);
        uploader.want(MAIN.into(), 2_000);
        assert_eq!(uploader.next(UPLOADS_MAX, &[MAIN.to_owned()], Some(&pool)).iter().map(|(v, id, _)| (v.as_str(), *id)).collect::<Vec<_>>(), [(MAIN, 2_000)], "a view no longer passed on, a chunk no longer kept");
        uploader.want(MAIN.into(), 0);
        assert!(uploader.next(UPLOADS_MAX, &[MAIN.to_owned()], None).is_empty(), "nothing passed on");
        assert!(uploader.queued.is_empty());
    }

    #[test]
    fn an_uploader_sends_each_chunk_once_while_the_pool_keeps_it() {
        let pool = Kept(HashMap::from([(MAIN.to_owned(), chunks([0, 2_000]))]));
        let offered = [MAIN.to_owned()];
        let mut uploader = Uploader::new(Instant::now());
        for _ in 0..5 {
            uploader.want(MAIN.into(), 0);
        }
        assert_eq!(uploader.queued.len(), 1, "a want waiting already");
        assert_eq!(ids(&uploader.next(UPLOADS_MAX, &offered, Some(&pool))), [0]);
        uploader.want(MAIN.into(), 0);
        assert!(uploader.next(UPLOADS_MAX, &offered, Some(&pool)).is_empty(), "sent already");
        uploader.forget(&HashMap::from([(MAIN.to_owned(), chunks([2_000]))]));
        uploader.want(MAIN.into(), 0);
        assert_eq!(ids(&uploader.next(UPLOADS_MAX, &offered, Some(&pool))), [0], "the pool let it go, then kept it again");
    }

    #[test]
    fn an_uploader_s_rate_is_the_bytes_sent_since_the_last_one() {
        let start = Instant::now();
        let mut uploader = Uploader::new(start);
        uploader.uploaded.fetch_add(500_000, Ordering::Relaxed);
        assert_eq!(uploader.rate(start + Duration::from_millis(500)), 1_000_000);
        uploader.uploaded.fetch_add(100_000, Ordering::Relaxed);
        assert_eq!(uploader.rate(start + Duration::from_millis(1_500)), 100_000);
        assert_eq!(uploader.rate(start + Duration::from_millis(1_500)), 0, "nothing more, and no time is one millisecond");
    }
}
