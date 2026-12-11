//! Coop repair: what each member's relay keeps of the host's views it plays itself, and the chunks one of them could
//! not fetch in time, asked of the others. Followers only talk to the host, which knows who keeps what: it answers
//! from its own pool or asks a follower that keeps the chunk, then passes it on. Two members repair each other only when
//! they play the same rendition of the view: the fingerprints of their chunks at the same time on the broadcaster's
//! clock agree.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::mpsc;

use super::restream::Pool;
use crate::chunk::Framed;
use crate::protocol::{Chunk, HAVE_MAX, Message};

/// Views one follower announces, at most: past them, a new view is not heard.
pub(super) const VIEWS_MAX: usize = 16;
/// The host, among the members: followers count from 1.
pub(super) const HOST: u32 = 0;
/// A chunk asked of a member and not come back after this long is asked again on the next want.
const PENDING_FOR: Duration = Duration::from_secs(10);
/// Chunks asked of the members at the same time, at most.
const PENDING_MAX: usize = 256;
/// A follower waits this long for a chunk it asked for: past it, a late answer is dropped.
const ASKED_FOR: Duration = Duration::from_secs(30);
/// A chunk a follower asked for and still wants is asked again after this long: the host may not have known who keeps
/// it, nor who plays the same rendition.
const ASK_AGAIN: Duration = Duration::from_secs(2);
/// Fingerprints the host keeps of one follower's view, the newest.
const PRINTS_KEPT: usize = 8;

/// What a member's relay keeps of the views it plays itself, and where the chunks the group sends back go. Never a
/// protected or decoded view, nor one its provider keeps to itself: its relay keeps nothing of them.
pub trait Coop: Pool {
    /// A chunk of `view` the relay wanted, sent back by the group.
    fn repaired(&self, view: &str, chunk: Chunk, body: Bytes);
    /// Where the player of `view` is, on the broadcaster's clock: the relay's deadlines run from it.
    fn playhead(&self, view: &str, at: i64);
    /// The fingerprint of chunk `id` of `view`: the same for the same rendition, whoever fetched it.
    fn print(&self, view: &str, id: i64) -> Option<u64>;
}

/// What the host tells one follower's loop to do for the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Order {
    /// Ask the follower for a chunk it keeps.
    Ask { view: String, chunk: i64 },
    /// Send the follower a chunk it wanted.
    Send { view: String, chunk: i64, body: Bytes },
}

/// A chunk asked of a member: who waits for it, since when.
struct Pending {
    chunk: Chunk,
    waiting: Vec<u32>,
    since: Instant,
}

/// What the host knows each follower keeps, and the chunks asked of them.
#[derive(Default)]
pub(super) struct Hub {
    /// Chunk ids by view, by follower.
    kept: HashMap<u32, HashMap<String, BTreeSet<i64>>>,
    /// The newest fingerprints by chunk id, by view, by follower.
    prints: HashMap<u32, HashMap<String, BTreeMap<i64, u64>>>,
    /// Each follower's loop.
    orders: HashMap<u32, mpsc::Sender<Order>>,
    pending: HashMap<(String, i64), Pending>,
}

impl Hub {
    pub(super) fn joined(&mut self, member: u32, orders: mpsc::Sender<Order>) {
        self.orders.insert(member, orders);
    }

    pub(super) fn left(&mut self, member: u32) {
        self.kept.remove(&member);
        self.prints.remove(&member);
        self.orders.remove(&member);
        for pending in self.pending.values_mut() {
            pending.waiting.retain(|m| *m != member);
        }
        self.pending.retain(|_, p| !p.waiting.is_empty());
    }

    /// What `member` keeps of `view` now: none takes the view back.
    pub(super) fn have(&mut self, member: u32, view: String, chunks: &[Chunk]) {
        let views = self.kept.entry(member).or_default();
        if chunks.is_empty() {
            views.remove(&view);
            if let Some(prints) = self.prints.get_mut(&member) {
                prints.remove(&view);
            }
        } else if views.len() < VIEWS_MAX || views.contains_key(&view) {
            let newest = chunks.len().saturating_sub(HAVE_MAX);
            views.insert(view, chunks[newest..].iter().map(|c| c.id).collect());
        }
        if views.is_empty() {
            self.kept.remove(&member);
        }
    }

    /// The fingerprint of chunk `id` of `view` that `member` sent: a view it announced.
    pub(super) fn print(&mut self, member: u32, view: &str, id: i64, print: u64) {
        if !self.kept.get(&member).is_some_and(|views| views.contains_key(view)) {
            return;
        }
        let prints = self.prints.entry(member).or_default().entry(view.to_owned()).or_default();
        prints.insert(id, print);
        while prints.len() > PRINTS_KEPT {
            prints.pop_first();
        }
    }

    fn print_of(&self, member: u32, view: &str, id: i64, own: Option<&dyn Coop>) -> Option<u64> {
        if member == HOST {
            own?.print(view, id)
        } else {
            self.prints.get(&member)?.get(view)?.get(&id).copied()
        }
    }

    /// Whether `a` and `b` play the same rendition of `view`: their fingerprints of the newest chunk both have agree.
    /// Unknown until they have one.
    fn agree(&self, a: u32, b: u32, view: &str, own: Option<&dyn Coop>) -> bool {
        let follower = if a == HOST { b } else { a };
        let Some(prints) = self.prints.get(&follower).and_then(|views| views.get(view)) else { return false };
        prints.keys().rev().find_map(|&id| Some(self.print_of(a, view, id, own)? == self.print_of(b, view, id, own)?)).unwrap_or(false)
    }

    /// The followers but `but` that keep chunk `id` of `view`, in the order they joined.
    fn keepers(&self, view: &str, id: i64, but: u32) -> Vec<u32> {
        let mut keepers: Vec<u32> = self.kept.iter().filter(|(m, views)| **m != but && views.get(view).is_some_and(|ids| ids.contains(&id))).map(|(m, _)| *m).collect();
        keepers.sort_unstable();
        keepers
    }

    /// `member` wants `chunk` of `view`: the body when the host's own pool `own` answers at once (never for the host
    /// itself), else it waits for the chunk asked of a follower that keeps it, if any.
    pub(super) fn want(&mut self, member: u32, view: &str, chunk: Chunk, own: Option<&dyn Coop>, now: Instant) -> Option<Bytes> {
        self.pending.retain(|_, p| now.saturating_duration_since(p.since) < PENDING_FOR);
        if member != HOST
            && self.agree(member, HOST, view, own)
            && let Some(body) = own.and_then(|own| own.chunk(view, chunk.id))
        {
            return Some(body);
        }
        let key = (view.to_owned(), chunk.id);
        if let Some(pending) = self.pending.get_mut(&key) {
            if !pending.waiting.contains(&member) {
                pending.waiting.push(member);
            }
            if member == HOST {
                pending.chunk = chunk;
            }
            return None;
        }
        if self.pending.len() >= PENDING_MAX {
            return None;
        }
        let asked = self.keepers(view, chunk.id, member).into_iter().filter(|keeper| self.agree(member, *keeper, view, own)).find(|keeper| {
            self.orders.get(keeper).is_some_and(|orders| orders.try_send(Order::Ask { view: view.to_owned(), chunk: chunk.id }).is_ok())
        });
        if asked.is_some() {
            self.pending.insert(key, Pending { chunk, waiting: vec![member], since: now });
        }
        None
    }

    /// A chunk a follower sent: to the members that wait for it, the host's own into `own`.
    pub(super) fn arrived(&mut self, view: &str, id: i64, body: &Bytes, own: Option<&dyn Coop>) {
        let Some(pending) = self.pending.remove(&(view.to_owned(), id)) else { return };
        for member in pending.waiting {
            if member == HOST {
                if let Some(own) = own {
                    own.repaired(view, pending.chunk, body.clone());
                }
            } else if let Some(orders) = self.orders.get(&member) {
                let _ = orders.try_send(Order::Send { view: view.to_owned(), chunk: id, body: body.clone() });
            }
        }
    }
}

/// A follower's side: what it told the host it keeps, and the chunks it asked the group for.
#[derive(Default)]
pub(super) struct Member {
    /// The app's view that keeps each of the host's views announced, and its chunks.
    announced: HashMap<String, (String, Vec<Chunk>)>,
    /// The app's view each chunk asked for is for, by the host's view and the chunk's id, and when it was asked.
    asked: HashMap<(String, i64), (String, Chunk, Instant)>,
    /// The fingerprint last sent of each of the host's views: its chunk and print.
    printed: HashMap<String, (i64, u64)>,
}

impl Member {
    /// What the app keeps now, by the host's view: a `Have` for each change since the last, an empty one for a view no
    /// longer kept.
    pub(super) fn announce(&mut self, kept: HashMap<String, (String, Vec<Chunk>)>) -> Vec<Message> {
        let mut out: Vec<Message> = self.announced.keys().filter(|v| !kept.contains_key(*v)).map(|view| Message::Have { view: view.clone(), chunks: Vec::new() }).collect();
        for (view, (_, chunks)) in &kept {
            if self.announced.get(view).map(|(_, c)| c) != Some(chunks) {
                out.push(Message::Have { view: view.clone(), chunks: chunks.clone() });
            }
        }
        self.announced = kept;
        out
    }

    /// The fingerprint of the newest chunk kept of each view announced, each change once.
    pub(super) fn prints(&mut self, coop: &dyn Coop) -> Vec<Message> {
        let announced = &self.announced;
        self.printed.retain(|view, _| announced.contains_key(view));
        let mut out = Vec::new();
        for (view, (local, chunks)) in &self.announced {
            let Some(newest) = chunks.last() else { continue };
            let Some(hash) = coop.print(local, newest.id) else { continue };
            if self.printed.insert(view.clone(), (newest.id, hash)) != Some((newest.id, hash)) {
                out.push(Message::Print { view: view.clone(), chunk: newest.id, hash });
            }
        }
        out
    }

    /// The app's view that keeps the host's `view`.
    pub(super) fn keeper(&self, view: &str) -> Option<&str> {
        self.announced.get(view).map(|(local, _)| local.as_str())
    }

    /// The app's `local` view, which plays the host's `view`, wants `chunk`: the `Want` to send, unless it was asked.
    pub(super) fn ask(&mut self, view: String, local: String, chunk: Chunk, now: Instant) -> Option<Message> {
        self.asked.retain(|_, (.., since)| now.saturating_duration_since(*since) < ASKED_FOR);
        let key = (view.clone(), chunk.id);
        let again = self.asked.get(&key).map(|(.., since)| now.saturating_duration_since(*since) >= ASK_AGAIN);
        if again == Some(false) || (again.is_none() && self.asked.len() >= PENDING_MAX) {
            return None;
        }
        self.asked.insert(key, (local, chunk, now));
        Some(Message::Want { view, chunk: chunk.id })
    }

    /// A chunk come back for a want: the app's view it is for.
    pub(super) fn answered(&mut self, framed: &Framed) -> Option<(String, Chunk)> {
        self.asked.remove(&(framed.view.clone(), framed.id)).map(|(local, chunk, _)| (local, chunk))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::protocol::MAIN;

    /// The host's own pool: chunk `id`'s body and print are `id` in `rendition`.
    #[derive(Default)]
    struct Own {
        ids: Vec<i64>,
        rendition: u64,
        repaired: Mutex<Vec<i64>>,
    }

    impl Pool for Own {
        fn chunks(&self, _: &str) -> Option<Vec<Chunk>> {
            Some(self.ids.iter().map(|&id| Chunk { id, duration: 2_000 }).collect())
        }

        fn chunk(&self, _: &str, id: i64) -> Option<Bytes> {
            self.ids.contains(&id).then(|| Bytes::copy_from_slice(&id.to_be_bytes()))
        }
    }

    impl Coop for Own {
        fn repaired(&self, _: &str, chunk: Chunk, _: Bytes) {
            self.repaired.lock().unwrap().push(chunk.id);
        }

        fn playhead(&self, _: &str, _: i64) {}

        fn print(&self, _: &str, id: i64) -> Option<u64> {
            self.ids.contains(&id).then(|| self.rendition ^ id.unsigned_abs())
        }
    }

    fn chunks(ids: impl IntoIterator<Item = i64>) -> Vec<Chunk> {
        ids.into_iter().map(|id| Chunk { id, duration: 2_000 }).collect()
    }

    /// A hub with `followers`, each keeping `ids` of `MAIN` printed as `rendition`, and their orders.
    fn hub(followers: &[(u32, &[i64], u64)]) -> (Hub, HashMap<u32, mpsc::Receiver<Order>>) {
        let mut hub = Hub::default();
        let mut orders = HashMap::new();
        for &(member, ids, rendition) in followers {
            let (send, receive) = mpsc::channel(8);
            hub.joined(member, send);
            orders.insert(member, receive);
            hub.have(member, MAIN.into(), &chunks(ids.iter().copied()));
            for &id in ids {
                hub.print(member, MAIN, id, rendition ^ id.unsigned_abs());
            }
        }
        (hub, orders)
    }

    fn chunk(id: i64) -> Chunk {
        Chunk { id, duration: 2_000 }
    }

    #[test]
    fn the_host_answers_a_want_from_its_own_pool() {
        let own = Own { ids: vec![0, 2_000], ..Own::default() };
        let (mut hub, mut orders) = hub(&[(1, &[0], 0)]);
        let body = hub.want(1, MAIN, chunk(2_000), Some(&own), Instant::now());
        assert_eq!(body, Some(Bytes::copy_from_slice(&2_000i64.to_be_bytes())));
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "nobody asked");
    }

    #[test]
    fn a_want_goes_to_a_follower_that_keeps_the_chunk_and_back_to_all_who_wait() {
        let own = Own { ids: vec![0], ..Own::default() };
        let (mut hub, mut orders) = hub(&[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0, 2_000], 0)]);
        let now = Instant::now();
        assert_eq!(hub.want(2, MAIN, chunk(2_000), Some(&own), now), None);
        assert_eq!(orders.get_mut(&1).unwrap().try_recv().unwrap(), Order::Ask { view: MAIN.into(), chunk: 2_000 }, "the first that joined");
        assert_eq!(hub.want(HOST, MAIN, chunk(2_000), Some(&own), now), None);
        assert!(orders.get_mut(&3).unwrap().try_recv().is_err(), "asked once");
        let body = Bytes::from_static(b"ts");
        hub.arrived(MAIN, 2_000, &body, Some(&own));
        assert_eq!(orders.get_mut(&2).unwrap().try_recv().unwrap(), Order::Send { view: MAIN.into(), chunk: 2_000, body });
        assert_eq!(*own.repaired.lock().unwrap(), [2_000]);
        hub.arrived(MAIN, 2_000, &Bytes::from_static(b"late"), Some(&own));
        assert!(orders.get_mut(&2).unwrap().try_recv().is_err(), "the first answer only");
    }

    #[test]
    fn members_on_another_rendition_never_repair_each_other() {
        let own = Own { ids: vec![0, 2_000], rendition: 7, ..Own::default() };
        let (mut hub, mut orders) = hub(&[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0], 7)]);
        assert_eq!(hub.want(2, MAIN, chunk(2_000), Some(&own), Instant::now()), None, "the host plays another rendition");
        assert_eq!(orders.get_mut(&1).unwrap().try_recv().unwrap(), Order::Ask { view: MAIN.into(), chunk: 2_000 });
        hub.arrived(MAIN, 2_000, &Bytes::new(), Some(&own));
        assert_eq!(hub.want(3, MAIN, chunk(2_000), Some(&own), Instant::now()), Some(Bytes::copy_from_slice(&2_000i64.to_be_bytes())), "the host's rendition");
        let (mut hub, mut orders) = self::hub(&[(1, &[0, 2_000], 0), (2, &[0], 5)]);
        assert_eq!(hub.want(2, MAIN, chunk(2_000), None, Instant::now()), None);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "another rendition is not asked");
        assert_eq!(hub.want(HOST, MAIN, chunk(2_000), Some(&own), Instant::now()), None);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "nor for the host");
    }

    #[test]
    fn members_without_a_fingerprint_in_common_are_not_known_to_agree() {
        let own = Own { ids: vec![0, 2_000], ..Own::default() };
        let mut hub = Hub::default();
        hub.have(1, MAIN.into(), &chunks([0]));
        assert_eq!(hub.want(1, MAIN, chunk(2_000), Some(&own), Instant::now()), None, "no print yet");
        hub.print(1, MAIN, 40_000, 1);
        assert_eq!(hub.want(1, MAIN, chunk(2_000), Some(&own), Instant::now()), None, "none of the same chunk");
        hub.print(1, MAIN, 0, 0);
        assert!(hub.want(1, MAIN, chunk(2_000), Some(&own), Instant::now()).is_some());
        hub.print(2, MAIN, 0, 0);
        assert!(!hub.prints.contains_key(&2), "a print of a view not announced is not heard");
    }

    #[test]
    fn a_follower_that_left_or_an_old_want_is_forgotten() {
        let (mut hub, mut orders) = hub(&[(1, &[0, 2_000], 0), (2, &[0], 0)]);
        let start = Instant::now();
        hub.want(2, MAIN, chunk(2_000), None, start);
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        hub.want(2, MAIN, chunk(2_000), None, start + PENDING_FOR);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_ok(), "asked again once the first went unanswered");
        hub.left(2);
        assert!(hub.pending.is_empty(), "nobody waits any more");
        hub.left(1);
        assert_eq!(hub.want(HOST, MAIN, chunk(2_000), None, start), None);
        assert!(hub.kept.is_empty() && hub.prints.is_empty() && hub.orders.is_empty());
    }

    #[test]
    fn a_follower_keeps_at_most_its_views_and_takes_one_back_with_none() {
        let mut hub = Hub::default();
        for i in 0..VIEWS_MAX + 1 {
            hub.have(1, format!("tile{i}"), &chunks([0]));
        }
        assert_eq!(hub.kept[&1].len(), VIEWS_MAX);
        hub.have(1, "tile0".into(), &chunks((0..HAVE_MAX as i64 + 3).map(|i| i * 2_000)));
        assert_eq!(hub.kept[&1]["tile0"].first(), Some(&6_000), "the newest");
        for i in 0..VIEWS_MAX {
            hub.have(1, format!("tile{i}"), &[]);
        }
        assert!(hub.kept.is_empty());
    }

    #[test]
    fn a_member_says_each_change_once_and_asks_once() {
        let own = Own { ids: vec![0, 2_000], ..Own::default() };
        let mut member = Member::default();
        let kept = |ids: &[i64]| HashMap::from([(MAIN.to_owned(), ("tile1".to_owned(), chunks(ids.iter().copied())))]);
        assert_eq!(member.announce(kept(&[0, 2_000])), [Message::Have { view: MAIN.into(), chunks: chunks([0, 2_000]) }]);
        assert_eq!(member.prints(&own), [Message::Print { view: MAIN.into(), chunk: 2_000, hash: 2_000 }]);
        assert_eq!(member.announce(kept(&[0, 2_000])), []);
        assert_eq!(member.prints(&own), []);
        assert_eq!(member.keeper(MAIN), Some("tile1"));
        assert_eq!(member.announce(HashMap::new()), [Message::Have { view: MAIN.into(), chunks: Vec::new() }]);
        assert_eq!(member.prints(&own), []);
        assert_eq!(member.keeper(MAIN), None);

        let now = Instant::now();
        assert_eq!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now), Some(Message::Want { view: MAIN.into(), chunk: 4_000 }));
        assert_eq!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now), None, "asked already");
        assert!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now + ASK_AGAIN).is_some(), "still wanted, asked again");
        let framed = |id| Framed { view: MAIN.into(), id, body: Bytes::new() };
        assert_eq!(member.answered(&framed(6_000)), None, "not asked");
        assert_eq!(member.answered(&framed(4_000)), Some(("tile1".to_owned(), chunk(4_000))));
        assert_eq!(member.answered(&framed(4_000)), None, "the first answer only");
        member.ask(MAIN.into(), "tile1".into(), chunk(8_000), now);
        assert!(member.ask(MAIN.into(), "tile1".into(), chunk(10_000), now + ASKED_FOR).is_some());
        assert_eq!(member.answered(&framed(8_000)), None, "too late");
    }
}
