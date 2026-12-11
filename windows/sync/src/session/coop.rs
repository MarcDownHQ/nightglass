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
