//! A follower's views the host passes on: which, the chunks the host keeps of each, and those asked for.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bytes::Bytes;

use crate::chunk::Framed;
use crate::protocol::{Chunk, HAVE_MAX, HostState, StreamRef};

/// A follower's missing views the host hears of, at most.
pub(super) const MISSING_MAX: usize = 16;
/// A follower starts a view passed on to it this far behind the newest chunk the host keeps.
const RESTREAM_FROM: i64 = 20_000;
/// Chunks a follower asks for at once, at most.
const WANTS_MAX: usize = 32;

/// What a host passes on to the followers that cannot open a view themselves: the chunks its relay keeps of it.
pub trait Pool: Send + std::marker::Sync + 'static {
    /// The chunks kept of `view`, oldest first; None when it is not passed on (protected, not shareable, not relayed).
    fn chunks(&self, view: &str) -> Option<Vec<Chunk>>;
    fn chunk(&self, view: &str, id: i64) -> Option<Bytes>;
}

/// Where a follower's chunks of the views the host passes on go: what its player opens them from.
pub trait Sink: Send + std::marker::Sync + 'static {
    fn chunk(&self, view: &str, chunk: Chunk, body: Bytes);
    /// `view` is no longer passed on, or plays another channel: what came of it is dropped.
    fn ended(&self, view: &str);
}

/// What came of a message for the views passed on, for the sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Event {
    Chunk { view: String, chunk: Chunk, body: Bytes },
    /// The view is no longer passed on, or plays another channel.
    Ended(String),
}

impl Event {
    pub(super) fn to(self, sink: &dyn Sink) {
        match self {
            Event::Chunk { view, chunk, body } => sink.chunk(&view, chunk, body),
            Event::Ended(view) => sink.ended(&view),
        }
    }
}

/// What a follower knows of the host's stream in a view passed on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Known {
    /// Passed on before the host's first state said what it plays.
    Unseen,
    Plays(Option<StreamRef>),
}

/// The host's views passed on to a follower.
#[derive(Default)]
pub(super) struct Restreamed {
    pub(super) views: Vec<String>,
    /// The host's stream of each: another stream starts the view over.
    streams: HashMap<String, Known>,
    /// The chunks the host keeps of each, by id.
    held: HashMap<String, BTreeMap<i64, Chunk>>,
    /// The chunks asked for, by view.
    asked: HashMap<String, BTreeSet<i64>>,
}

fn stream_of(host: &HostState, view: &str) -> Option<StreamRef> {
    host.view(view)?.stream.clone()
}

impl Restreamed {
    /// The views passed on now: the others end.
    pub(super) fn offered(&mut self, mut views: Vec<String>, host: Option<&HostState>) -> Vec<Event> {
        views.truncate(MISSING_MAX);
        let ended = self.views.iter().filter(|v| !views.contains(v)).map(|v| Event::Ended(v.clone())).collect();
        self.views = views;
        let views = &self.views;
        self.streams.retain(|v, _| views.contains(v));
        self.held.retain(|v, _| views.contains(v));
        self.asked.retain(|v, _| views.contains(v));
        for view in views {
            self.streams.entry(view.clone()).or_insert_with(|| host.map_or(Known::Unseen, |host| Known::Plays(stream_of(host, view))));
        }
        ended
    }

    /// The host's state: a view passed on that plays another stream than before starts over.
    pub(super) fn host(&mut self, host: &HostState) -> Vec<Event> {
        let mut ended = Vec::new();
        for view in &self.views {
            let now = Known::Plays(stream_of(host, view));
            let before = self.streams.insert(view.clone(), now.clone());
            if matches!(before, Some(before @ Known::Plays(_)) if before != now) {
                self.held.remove(view);
                self.asked.remove(view);
                ended.push(Event::Ended(view.clone()));
            }
        }
        ended
    }

    /// What the host keeps of `view`: the chunks to ask for, oldest first.
    pub(super) fn have(&mut self, view: &str, chunks: &[Chunk]) -> Vec<i64> {
        if !self.views.iter().any(|v| v == view) {
            return Vec::new();
        }
        let (Some(oldest), Some(newest)) = (chunks.iter().map(|c| c.id).min(), chunks.iter().map(|c| c.id).max()) else { return Vec::new() };
        let asked = self.asked.entry(view.to_owned()).or_default();
        asked.retain(|&id| id >= oldest);
        let from = asked.first().copied().unwrap_or(newest.saturating_sub(RESTREAM_FROM));
        let mut ids: Vec<i64> = chunks.iter().map(|c| c.id).filter(|id| *id >= from && !asked.contains(id)).collect();
        ids.sort_unstable();
        ids.truncate(WANTS_MAX);
        asked.extend(&ids);
        while asked.len() > HAVE_MAX {
            asked.pop_first();
        }
        let held = self.held.entry(view.to_owned()).or_default();
        held.extend(chunks.iter().map(|c| (c.id, *c)));
        held.retain(|&id, _| id >= oldest);
        while held.len() > HAVE_MAX {
            held.pop_first();
        }
        ids
    }

    /// A chunk's body, for the sink when its view is still passed on and it was asked for.
    pub(super) fn arrived(&self, framed: Framed) -> Option<Event> {
        if !self.asked.get(&framed.view)?.contains(&framed.id) {
            return None;
        }
        let chunk = *self.held.get(&framed.view)?.get(&framed.id)?;
        Some(Event::Chunk { view: framed.view, chunk, body: framed.body })
    }

    pub(super) fn end(&mut self) -> Vec<Event> {
        self.offered(Vec::new(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Flow;
    use crate::protocol::{MAIN, View};

    fn chunks(ids: impl IntoIterator<Item = i64>) -> Vec<Chunk> {
        ids.into_iter().map(|id| Chunk { id, duration: 2_000 }).collect()
    }

    #[test]
    fn a_follower_asks_from_a_little_behind_the_newest_then_for_each_new_chunk() {
        let mut restream = Restreamed::default();
        assert_eq!(restream.have(MAIN, &chunks([0, 2_000])), Vec::<i64>::new(), "not passed on");
        restream.offered(vec![MAIN.into()], None);
        let held = chunks((0..30).map(|i| i * 2_000));
        assert_eq!(restream.have(MAIN, &held), (19..30).map(|i| i * 2_000).collect::<Vec<_>>());
        assert_eq!(restream.have(MAIN, &held), Vec::<i64>::new());
        assert_eq!(restream.have(MAIN, &chunks((1..31).map(|i| i * 2_000))), [60_000]);
    }

    fn chunk(view: &str, id: i64, body: &'static [u8]) -> Event {
        Event::Chunk { view: view.into(), chunk: Chunk { id, duration: 2_000 }, body: Bytes::from_static(body) }
    }

    #[test]
    fn a_view_that_changes_channel_or_stops_being_passed_on_ends() {
        let view = |stream: Option<StreamRef>| View { id: MAIN.into(), stream, position: None, paused: false };
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = |stream| HostState { views: vec![view(stream)], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        assert_eq!(restream.offered(vec![MAIN.into()], Some(&host(Some(tf1.clone())))), []);
        restream.have(MAIN, &chunks([0]));
        assert_eq!(restream.arrived(Framed { flow: Flow::Restream, view: MAIN.into(), id: 0, body: Bytes::from_static(&[1, 2, 3]) }), Some(chunk(MAIN, 0, &[1, 2, 3])));
        assert_eq!(restream.arrived(Framed { flow: Flow::Restream, view: MAIN.into(), id: 7, body: Bytes::from_static(&[1]) }), None, "not held");
        assert_eq!(restream.host(&host(Some(tf1))), []);
        assert_eq!(restream.host(&host(None)), [Event::Ended(MAIN.into())]);
        assert!(restream.asked.is_empty());
        assert_eq!(restream.end(), [Event::Ended(MAIN.into())]);
        assert_eq!(restream.end(), []);
    }

    #[test]
    fn a_view_passed_on_before_the_host_s_first_state_keeps_going() {
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = HostState { views: vec![View { id: MAIN.into(), stream: Some(tf1), position: None, paused: false }], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        assert_eq!(restream.offered(vec![MAIN.into()], None), []);
        assert_eq!(restream.have(MAIN, &chunks([0])), [0]);
        assert_eq!(restream.host(&host), [], "the first state says what plays, nothing ends");
        assert_eq!(restream.arrived(Framed { flow: Flow::Restream, view: MAIN.into(), id: 0, body: Bytes::from_static(&[1]) }), Some(chunk(MAIN, 0, &[1])));
    }

    #[test]
    fn a_follower_holds_what_a_host_says_within_bounds_and_takes_only_what_it_asked() {
        let mut restream = Restreamed::default();
        restream.offered((0..100).map(|i| format!("v{i}")).collect(), None);
        assert_eq!(restream.views.len(), MISSING_MAX);
        restream.offered(vec![MAIN.into()], None);
        for round in 0..10 {
            restream.have(MAIN, &chunks((0..HAVE_MAX as i64).map(|i| (round * HAVE_MAX as i64 + i) * 2_000).chain([0])));
        }
        assert!(restream.held[MAIN].len() <= HAVE_MAX);
        assert!(restream.asked[MAIN].len() <= HAVE_MAX);
        let newest = *restream.held[MAIN].keys().next_back().unwrap();
        assert_eq!(restream.arrived(Framed { flow: Flow::Restream, view: MAIN.into(), id: newest, body: Bytes::from_static(&[1]) }), None, "held, never asked");
    }
}
