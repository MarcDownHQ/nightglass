//! Coop repair: what each member's relay keeps of the host's views it plays itself. Followers only talk to the
//! host, which knows who keeps what.

use std::collections::{BTreeSet, HashMap};

use crate::protocol::{Chunk, HAVE_MAX};

/// Views one follower announces, at most: past them, a new view is not heard.
pub(super) const VIEWS_MAX: usize = 16;

/// What the host knows each follower keeps.
#[derive(Default)]
pub(super) struct Hub {
    /// Chunk ids by view, by follower.
    kept: HashMap<u32, HashMap<String, BTreeSet<i64>>>,
}

impl Hub {
    /// What `member` keeps of `view` now: none takes the view back.
    pub(super) fn have(&mut self, member: u32, view: String, chunks: &[Chunk]) {
        let views = self.kept.entry(member).or_default();
        if chunks.is_empty() {
            views.remove(&view);
        } else if views.len() < VIEWS_MAX || views.contains_key(&view) {
            let newest = chunks.len().saturating_sub(HAVE_MAX);
            views.insert(view, chunks[newest..].iter().map(|c| c.id).collect());
        }
        if views.is_empty() {
            self.kept.remove(&member);
        }
    }

    pub(super) fn left(&mut self, member: u32) {
        self.kept.remove(&member);
    }
}
