//! Coop repair: what each member's relay keeps of the host's views it plays itself, and the chunks one of them could
//! not fetch in time, asked of the others. Followers only talk to the host, which knows who keeps what: it answers
//! from its own pool or asks a follower that keeps the chunk, then passes it on. Two members repair each other only when
//! they play the same rendition of the view: the fingerprints of their chunks at the same time on the broadcaster's
//! clock agree.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::mpsc;

use super::restream::Pool;
use crate::chunk::Framed;
use crate::protocol::{Chunk, HAVE_MAX, Message};

/// Views one follower announces, at most: past them, a new view is not heard.
pub(super) const VIEWS_MAX: usize = 16;
/// A chunk asked of a member and not come back after this long is asked again on the next want.
const PENDING_FOR: Duration = Duration::from_secs(10);
/// Chunks asked of the members at the same time, at most.
const PENDING_MAX: usize = 256;
/// Chunks asked of the members that one follower waits for at the same time, at most.
const PENDING_EACH: usize = 32;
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

/// A member of the group, as the host knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Peer {
    Host,
    /// Counted from 1 in the order they joined.
    Follower(u32),
}

/// A chunk asked of a follower: the follower asked, the followers that wait for it, the host's own relay when it does
/// (with the chunk's length, which only the host's relay knows), and since when.
struct Pending {
    keeper: u32,
    followers: Vec<u32>,
    host: Option<Chunk>,
    since: Instant,
}

/// What the host knows each follower keeps, and the chunks asked of them.
pub(super) struct Hub {
    /// What the host's own relay keeps, and where the chunks it wanted go.
    own: Option<Arc<dyn Coop>>,
    /// Chunk ids by view, by follower.
    kept: HashMap<u32, HashMap<String, BTreeSet<i64>>>,
    /// The newest fingerprints by chunk id, by view, by follower.
    prints: HashMap<u32, HashMap<String, BTreeMap<i64, u64>>>,
    /// Each follower's loop.
    orders: HashMap<u32, mpsc::Sender<Order>>,
    pending: HashMap<(String, i64), Pending>,
    /// The chunks sent each follower, while a member keeps them: each is sent once.
    served: HashMap<u32, HashSet<(String, i64)>>,
    /// The chunks each follower lent, while it keeps them: it lends each once.
    lent: HashMap<u32, HashSet<(String, i64)>>,
}

impl Hub {
    pub(super) fn new(own: Option<Arc<dyn Coop>>) -> Self {
        Self { own, kept: HashMap::new(), prints: HashMap::new(), orders: HashMap::new(), pending: HashMap::new(), served: HashMap::new(), lent: HashMap::new() }
    }

    pub(super) fn joined(&mut self, follower: u32, orders: mpsc::Sender<Order>) {
        self.orders.insert(follower, orders);
    }

    pub(super) fn left(&mut self, follower: u32) {
        self.kept.remove(&follower);
        self.prints.remove(&follower);
        self.orders.remove(&follower);
        self.served.remove(&follower);
        self.lent.remove(&follower);
        for pending in self.pending.values_mut() {
            pending.followers.retain(|f| *f != follower);
        }
        self.pending.retain(|_, p| p.keeper != follower && (!p.followers.is_empty() || p.host.is_some()));
    }

    /// What `follower` keeps of `view` now: none takes the view back.
    pub(super) fn have(&mut self, follower: u32, view: String, chunks: &[Chunk]) {
        let views = self.kept.entry(follower).or_default();
        if chunks.is_empty() {
            views.remove(&view);
            if let Some(prints) = self.prints.get_mut(&follower) {
                prints.remove(&view);
            }
        } else if views.len() < VIEWS_MAX || views.contains_key(&view) {
            let newest = chunks.len().saturating_sub(HAVE_MAX);
            views.insert(view.clone(), chunks[newest..].iter().map(|c| c.id).collect());
        }
        if let Some(lent) = self.lent.get_mut(&follower) {
            lent.retain(|(v, id)| v != &view || views.get(&view).is_some_and(|ids| ids.contains(id)));
        }
        if views.is_empty() {
            self.kept.remove(&follower);
        }
    }

    /// The fingerprint of chunk `id` of `view` that `follower` sent: a view it announced.
    pub(super) fn print(&mut self, follower: u32, view: &str, id: i64, print: u64) {
        if !self.kept.get(&follower).is_some_and(|views| views.contains_key(view)) {
            return;
        }
        let prints = self.prints.entry(follower).or_default().entry(view.to_owned()).or_default();
        prints.insert(id, print);
        while prints.len() > PRINTS_KEPT {
            prints.pop_first();
        }
    }

    fn print_of(&self, peer: Peer, view: &str, id: i64) -> Option<u64> {
        match peer {
            Peer::Host => self.own.as_ref()?.print(view, id),
            Peer::Follower(follower) => self.prints.get(&follower)?.get(view)?.get(&id).copied(),
        }
    }

    /// Whether `a` and `b` play the same rendition of `view`: their fingerprints of the newest chunk both have agree.
    /// Unknown until they have one.
    fn agree(&self, a: Peer, b: Peer, view: &str) -> bool {
        let sent = |peer| match peer {
            Peer::Follower(follower) => self.prints.get(&follower)?.get(view),
            Peer::Host => None,
        };
        let Some(prints) = sent(a).or_else(|| sent(b)) else { return false };
        prints.keys().rev().find_map(|&id| Some(self.print_of(a, view, id)? == self.print_of(b, view, id)?)).unwrap_or(false)
    }

    /// The followers but `but` that keep chunk `id` of `view`, in the order they joined.
    fn keepers(&self, view: &str, id: i64, but: Peer) -> Vec<u32> {
        let mut keepers: Vec<u32> = self.kept.iter().filter(|(f, views)| but != Peer::Follower(**f) && views.get(view).is_some_and(|ids| ids.contains(&id))).map(|(f, _)| *f).collect();
        keepers.sort_unstable();
        keepers
    }

    /// `follower` wants chunk `id` of `view`: the body when the host's own relay keeps it of the same rendition, else it
    /// waits for the chunk asked of a follower that keeps it, if any. A chunk sent it already is not sent again.
    pub(super) fn want(&mut self, follower: u32, view: &str, id: i64, now: Instant) -> Option<Bytes> {
        if self.served.get(&follower).is_some_and(|served| served.contains(&(view.to_owned(), id))) {
            return None;
        }
        if self.agree(Peer::Follower(follower), Peer::Host, view)
            && let Some(body) = self.own.as_ref().and_then(|own| own.chunk(view, id))
        {
            self.served.entry(follower).or_default().insert((view.to_owned(), id));
            return Some(body);
        }
        if let Some(pending) = self.wait(Peer::Follower(follower), view, id, now)
            && !pending.followers.contains(&follower)
        {
            pending.followers.push(follower);
        }
        None
    }

    /// The host's own relay wants `chunk` of `view`: it waits for the chunk asked of a follower that keeps it, if any.
    pub(super) fn want_own(&mut self, view: &str, chunk: Chunk, now: Instant) {
        if let Some(pending) = self.wait(Peer::Host, view, chunk.id, now) {
            pending.host = Some(chunk);
        }
    }

    /// What waits for chunk `id` of `view`, asked of a follower that keeps it and agrees with `peer` unless asked
    /// already: None when nobody could be asked.
    fn wait(&mut self, peer: Peer, view: &str, id: i64, now: Instant) -> Option<&mut Pending> {
        self.pending.retain(|_, p| now.saturating_duration_since(p.since) < PENDING_FOR);
        if let Peer::Follower(follower) = peer
            && self.pending.values().filter(|p| p.followers.contains(&follower)).count() >= PENDING_EACH
        {
            return None;
        }
        let key = (view.to_owned(), id);
        if !self.pending.contains_key(&key) {
            if self.pending.len() >= PENDING_MAX {
                return None;
            }
            let asked = self
                .keepers(view, id, peer)
                .into_iter()
                .filter(|keeper| !self.lent.get(keeper).is_some_and(|lent| lent.contains(&key)) && self.agree(peer, Peer::Follower(*keeper), view))
                .find(|keeper| self.orders.get(keeper).is_some_and(|orders| orders.try_send(Order::Ask { view: view.to_owned(), chunk: id }).is_ok()));
            self.pending.insert(key.clone(), Pending { keeper: asked?, followers: Vec::new(), host: None, since: now });
        }
        let keeper = self.pending.get(&key)?.keeper;
        if !self.agree(peer, Peer::Follower(keeper), view) {
            return None;
        }
        self.pending.get_mut(&key)
    }

    /// Whether chunk `id` of `view` was asked of `keeper` and has not come back.
    pub(super) fn asked(&self, keeper: u32, view: &str, id: i64) -> bool {
        self.pending.get(&(view.to_owned(), id)).is_some_and(|pending| pending.keeper == keeper)
    }

    /// A chunk `keeper` sent: to the followers that wait for it, and the host's own relay when it does. Dropped unless
    /// it was asked of `keeper`.
    pub(super) fn arrived(&mut self, keeper: u32, view: &str, id: i64, body: &Bytes) {
        let key = (view.to_owned(), id);
        if self.pending.get(&key).is_none_or(|pending| pending.keeper != keeper) {
            return;
        }
        let Some(pending) = self.pending.remove(&key) else { return };
        self.lent.entry(keeper).or_default().insert(key.clone());
        for follower in pending.followers {
            if self.orders.get(&follower).is_some_and(|orders| orders.try_send(Order::Send { view: view.to_owned(), chunk: id, body: body.clone() }).is_ok()) {
                self.served.entry(follower).or_default().insert(key.clone());
            }
        }
        if let (Some(chunk), Some(own)) = (pending.host, &self.own) {
            own.repaired(view, chunk, body.clone());
        }
    }

    /// The chunks sent `follower` that no member keeps any more are forgotten.
    pub(super) fn forget(&mut self, follower: u32) {
        let Some(served) = self.served.get_mut(&follower) else { return };
        let mut own: HashMap<String, Vec<i64>> = HashMap::new();
        served.retain(|(view, id)| {
            let ids = own.entry(view.clone()).or_insert_with(|| self.own.as_ref().and_then(|own| own.chunks(view)).unwrap_or_default().iter().map(|c| c.id).collect());
            ids.contains(id) || self.kept.values().any(|views| views.get(view).is_some_and(|ids| ids.contains(id)))
        });
        if served.is_empty() {
            self.served.remove(&follower);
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
    /// The chunks lent the host, while the app keeps them: each is lent once.
    lent: HashSet<(String, i64)>,
}

impl Member {
    /// What the app keeps now, by the host's view: a `Keeps` for each change since the last, an empty one for a view no
    /// longer kept.
    pub(super) fn announce(&mut self, kept: HashMap<String, (String, Vec<Chunk>)>) -> Vec<Message> {
        let mut out: Vec<Message> = self.announced.keys().filter(|v| !kept.contains_key(*v)).map(|view| Message::Keeps { view: view.clone(), chunks: Vec::new() }).collect();
        for (view, (_, chunks)) in &kept {
            if self.announced.get(view).map(|(_, c)| c) != Some(chunks) {
                out.push(Message::Keeps { view: view.clone(), chunks: chunks.clone() });
            }
        }
        self.lent.retain(|(view, id)| kept.get(view).is_some_and(|(_, chunks)| chunks.iter().any(|c| c.id == *id)));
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

    /// Whether chunk `id` of `view` is lent now: not when lent already.
    pub(super) fn lend(&mut self, view: &str, id: i64) -> bool {
        self.lent.insert((view.to_owned(), id))
    }

    /// The app's `local` view, which plays the host's `view`, wants `chunk`: the `Lacks` to send, unless it was asked.
    pub(super) fn ask(&mut self, view: String, local: String, chunk: Chunk, now: Instant) -> Option<Message> {
        self.asked.retain(|_, (.., since)| now.saturating_duration_since(*since) < ASKED_FOR);
        let key = (view.clone(), chunk.id);
        let again = self.asked.get(&key).map(|(.., since)| now.saturating_duration_since(*since) >= ASK_AGAIN);
        if again == Some(false) || (again.is_none() && self.asked.len() >= PENDING_MAX) {
            return None;
        }
        self.asked.insert(key, (local, chunk, now));
        Some(Message::Lacks { view, chunk: chunk.id })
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
        repaired: Mutex<Vec<Chunk>>,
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
            self.repaired.lock().unwrap().push(chunk);
        }

        fn playhead(&self, _: &str, _: i64) {}

        fn print(&self, _: &str, id: i64) -> Option<u64> {
            self.ids.contains(&id).then(|| self.rendition ^ id.unsigned_abs())
        }
    }

    fn chunks(ids: impl IntoIterator<Item = i64>) -> Vec<Chunk> {
        ids.into_iter().map(|id| Chunk { id, duration: 2_000 }).collect()
    }

    /// A hub whose host keeps `own`, with `followers`, each keeping `ids` of `MAIN` printed as `rendition`, and their
    /// orders.
    fn hub(own: Option<&Arc<Own>>, followers: &[(u32, &[i64], u64)]) -> (Hub, HashMap<u32, mpsc::Receiver<Order>>) {
        let mut hub = Hub::new(own.map(|own| own.clone() as Arc<dyn Coop>));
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
        let own = Arc::new(Own { ids: vec![0, 2_000], ..Own::default() });
        let (mut hub, mut orders) = hub(Some(&own), &[(1, &[0], 0)]);
        let body = hub.want(1, MAIN, 2_000, Instant::now());
        assert_eq!(body, Some(Bytes::copy_from_slice(&2_000i64.to_be_bytes())));
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "nobody asked");
    }

    #[test]
    fn a_want_goes_to_a_follower_that_keeps_the_chunk_and_back_to_all_who_wait() {
        let own = Arc::new(Own { ids: vec![0], ..Own::default() });
        let (mut hub, mut orders) = hub(Some(&own), &[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0, 2_000], 0)]);
        let now = Instant::now();
        assert_eq!(hub.want(2, MAIN, 2_000, now), None);
        assert_eq!(orders.get_mut(&1).unwrap().try_recv().unwrap(), Order::Ask { view: MAIN.into(), chunk: 2_000 }, "the first that joined");
        hub.want_own(MAIN, chunk(2_000), now);
        assert!(orders.get_mut(&3).unwrap().try_recv().is_err(), "asked once");
        let body = Bytes::from_static(b"ts");
        hub.arrived(1, MAIN, 2_000, &body);
        assert_eq!(orders.get_mut(&2).unwrap().try_recv().unwrap(), Order::Send { view: MAIN.into(), chunk: 2_000, body });
        assert_eq!(*own.repaired.lock().unwrap(), [chunk(2_000)], "with its length, as the host's relay wanted it");
        hub.arrived(1, MAIN, 2_000, &Bytes::from_static(b"late"));
        assert!(orders.get_mut(&2).unwrap().try_recv().is_err(), "the first answer only");
    }

    #[test]
    fn members_on_another_rendition_never_repair_each_other() {
        let own = Arc::new(Own { ids: vec![0, 2_000], rendition: 7, ..Own::default() });
        let (mut hub, mut orders) = hub(Some(&own), &[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0], 7)]);
        assert_eq!(hub.want(2, MAIN, 2_000, Instant::now()), None, "the host plays another rendition");
        assert_eq!(orders.get_mut(&1).unwrap().try_recv().unwrap(), Order::Ask { view: MAIN.into(), chunk: 2_000 });
        hub.arrived(1, MAIN, 2_000, &Bytes::new());
        assert_eq!(hub.want(3, MAIN, 2_000, Instant::now()), Some(Bytes::copy_from_slice(&2_000i64.to_be_bytes())), "the host's rendition");
        let (mut hub, mut orders) = self::hub(None, &[(1, &[0, 2_000], 0), (2, &[0], 5)]);
        assert_eq!(hub.want(2, MAIN, 2_000, Instant::now()), None);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "another rendition is not asked");
        let (mut hub, mut orders) = self::hub(Some(&own), &[(1, &[0, 2_000], 0)]);
        hub.want_own(MAIN, chunk(2_000), Instant::now());
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "nor for the host");
    }

    #[test]
    fn a_chunk_asked_already_is_not_sent_to_a_member_on_another_rendition() {
        let own = Arc::new(Own { ids: vec![0], rendition: 5, ..Own::default() });
        let (mut hub, mut orders) = hub(Some(&own), &[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0], 5)]);
        let now = Instant::now();
        assert_eq!(hub.want(2, MAIN, 2_000, now), None);
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        assert_eq!(hub.want(3, MAIN, 2_000, now), None);
        hub.want_own(MAIN, chunk(2_000), now);
        hub.arrived(1, MAIN, 2_000, &Bytes::from_static(b"ts"));
        assert!(orders.get_mut(&2).unwrap().try_recv().is_ok());
        assert!(orders.get_mut(&3).unwrap().try_recv().is_err(), "another rendition");
        assert!(own.repaired.lock().unwrap().is_empty(), "nor the host's");
    }

    #[test]
    fn one_follower_cannot_take_every_want_from_the_others() {
        let mut hub = Hub::new(None);
        let ids: Vec<i64> = (0..=i64::try_from(PENDING_EACH + 1).unwrap()).map(|i| i * 2_000).collect();
        let mut asked = Vec::new();
        for follower in 1..=3 {
            let (send, receive) = mpsc::channel(PENDING_MAX);
            hub.joined(follower, send);
            asked.push(receive);
            let kept = if follower == 1 { &ids[..] } else { &ids[..1] };
            hub.have(follower, MAIN.into(), &chunks(kept.iter().copied()));
            hub.print(follower, MAIN, 0, 0);
        }
        let now = Instant::now();
        for &id in &ids[1..] {
            hub.want(2, MAIN, id, now);
        }
        assert_eq!(hub.pending.len(), PENDING_EACH, "the last want past its share");
        hub.want(3, MAIN, ids[PENDING_EACH + 1], now);
        assert_eq!(hub.pending[&(MAIN.to_owned(), ids[PENDING_EACH + 1])].followers, [3], "another follower still heard");
        hub.want(2, MAIN, ids[1], now + PENDING_FOR);
        assert_eq!(hub.pending.len(), 1, "an old want frees its place");
    }

    #[test]
    fn members_without_a_fingerprint_in_common_are_not_known_to_agree() {
        let mut hub = Hub::new(Some(Arc::new(Own { ids: vec![0, 2_000], ..Own::default() })));
        hub.have(1, MAIN.into(), &chunks([0]));
        assert_eq!(hub.want(1, MAIN, 2_000, Instant::now()), None, "no print yet");
        hub.print(1, MAIN, 40_000, 1);
        assert_eq!(hub.want(1, MAIN, 2_000, Instant::now()), None, "none of the same chunk");
        hub.print(1, MAIN, 0, 0);
        assert!(hub.want(1, MAIN, 2_000, Instant::now()).is_some());
        hub.print(2, MAIN, 0, 0);
        assert!(!hub.prints.contains_key(&2), "a print of a view not announced is not heard");
    }

    #[test]
    fn a_follower_that_left_or_an_old_want_is_forgotten() {
        let (mut hub, mut orders) = hub(None, &[(1, &[0, 2_000], 0), (2, &[0], 0)]);
        let start = Instant::now();
        hub.want(2, MAIN, 2_000, start);
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        hub.want(2, MAIN, 2_000, start + PENDING_FOR);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_ok(), "asked again once the first went unanswered");
        hub.left(2);
        assert!(hub.pending.is_empty(), "nobody waits any more");
        hub.left(1);
        hub.want_own(MAIN, chunk(2_000), start);
        assert!(hub.pending.is_empty(), "nobody to ask");
        assert!(hub.kept.is_empty() && hub.prints.is_empty() && hub.orders.is_empty());
    }

    #[test]
    fn a_follower_is_sent_each_chunk_once_while_a_member_keeps_it() {
        let own = Arc::new(Own { ids: vec![0, 2_000], ..Own::default() });
        let (mut hub, mut orders) = hub(Some(&own), &[(1, &[0, 4_000], 0), (2, &[0], 0)]);
        let now = Instant::now();
        assert!(hub.want(2, MAIN, 2_000, now).is_some());
        assert_eq!(hub.want(2, MAIN, 2_000, now), None, "sent already");
        assert_eq!(hub.want(2, MAIN, 4_000, now), None);
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        hub.arrived(1, MAIN, 4_000, &Bytes::new());
        orders.get_mut(&2).unwrap().try_recv().unwrap();
        assert_eq!(hub.want(2, MAIN, 4_000, now), None, "sent already");
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "not asked again");
        hub.forget(2);
        assert_eq!(hub.served[&2].len(), 2, "still kept");
        hub.have(1, MAIN.into(), &chunks([0]));
        hub.forget(2);
        assert_eq!(hub.served[&2].len(), 1, "4_000 no longer kept");
        hub.left(2);
        assert!(hub.served.is_empty());
    }

    #[test]
    fn a_later_want_is_asked_of_a_keeper_that_has_not_lent_the_chunk() {
        let (mut hub, mut orders) = hub(None, &[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0], 0), (4, &[0, 2_000], 0)]);
        let now = Instant::now();
        hub.want(2, MAIN, 2_000, now);
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        hub.arrived(1, MAIN, 2_000, &Bytes::from_static(b"ts"));
        hub.want(3, MAIN, 2_000, now);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_err(), "lent already");
        assert_eq!(orders.get_mut(&4).unwrap().try_recv().unwrap(), Order::Ask { view: MAIN.into(), chunk: 2_000 });
        hub.arrived(4, MAIN, 2_000, &Bytes::from_static(b"ts"));
        assert!(orders.get_mut(&3).unwrap().try_recv().is_ok());
        hub.have(1, MAIN.into(), &chunks([0]));
        hub.have(1, MAIN.into(), &chunks([0, 2_000]));
        hub.served.clear();
        hub.want(2, MAIN, 2_000, now);
        assert!(orders.get_mut(&1).unwrap().try_recv().is_ok(), "let go, then kept again");
    }

    #[test]
    fn a_chunk_is_taken_back_only_from_the_follower_asked() {
        let (mut hub, mut orders) = hub(None, &[(1, &[0, 2_000], 0), (2, &[0], 0), (3, &[0], 0)]);
        hub.want(2, MAIN, 2_000, Instant::now());
        orders.get_mut(&1).unwrap().try_recv().unwrap();
        assert!(hub.asked(1, MAIN, 2_000));
        assert!(!hub.asked(3, MAIN, 2_000) && !hub.asked(1, MAIN, 4_000), "its stream refused before its body");
        hub.arrived(3, MAIN, 2_000, &Bytes::from_static(b"forged"));
        assert!(orders.get_mut(&2).unwrap().try_recv().is_err(), "not asked of 3");
        hub.arrived(3, MAIN, 6_000, &Bytes::new());
        assert!(orders.get_mut(&2).unwrap().try_recv().is_err(), "asked of nobody");
        hub.left(1);
        assert!(hub.pending.is_empty(), "the follower asked left");
    }

    #[test]
    fn a_member_lends_each_chunk_once_while_it_keeps_it() {
        let mut member = Member::default();
        let kept = |ids: &[i64]| HashMap::from([(MAIN.to_owned(), ("tile1".to_owned(), chunks(ids.iter().copied())))]);
        member.announce(kept(&[0, 2_000]));
        assert!(member.lend(MAIN, 2_000));
        assert!(!member.lend(MAIN, 2_000), "lent already");
        member.announce(kept(&[0, 2_000, 4_000]));
        assert!(!member.lend(MAIN, 2_000), "still kept");
        member.announce(kept(&[4_000]));
        member.announce(kept(&[2_000, 4_000]));
        assert!(member.lend(MAIN, 2_000), "let go, then kept again");
    }

    #[test]
    fn a_follower_keeps_at_most_its_views_and_takes_one_back_with_none() {
        let mut hub = Hub::new(None);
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
        assert_eq!(member.announce(kept(&[0, 2_000])), [Message::Keeps { view: MAIN.into(), chunks: chunks([0, 2_000]) }]);
        assert_eq!(member.prints(&own), [Message::Print { view: MAIN.into(), chunk: 2_000, hash: 2_000 }]);
        assert_eq!(member.announce(kept(&[0, 2_000])), []);
        assert_eq!(member.prints(&own), []);
        assert_eq!(member.keeper(MAIN), Some("tile1"));
        assert_eq!(member.announce(HashMap::new()), [Message::Keeps { view: MAIN.into(), chunks: Vec::new() }]);
        assert_eq!(member.prints(&own), []);
        assert_eq!(member.keeper(MAIN), None);

        let now = Instant::now();
        assert_eq!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now), Some(Message::Lacks { view: MAIN.into(), chunk: 4_000 }));
        assert_eq!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now), None, "asked already");
        assert!(member.ask(MAIN.into(), "tile1".into(), chunk(4_000), now + ASK_AGAIN).is_some(), "still wanted, asked again");
        let framed = |id| Framed { flow: crate::chunk::Flow::Repair, view: MAIN.into(), id, body: Bytes::new() };
        assert_eq!(member.answered(&framed(6_000)), None, "not asked");
        assert_eq!(member.answered(&framed(4_000)), Some(("tile1".to_owned(), chunk(4_000))));
        assert_eq!(member.answered(&framed(4_000)), None, "the first answer only");
        member.ask(MAIN.into(), "tile1".into(), chunk(8_000), now);
        assert!(member.ask(MAIN.into(), "tile1".into(), chunk(10_000), now + ASKED_FOR).is_some());
        assert_eq!(member.answered(&framed(8_000)), None, "too late");
    }
}
