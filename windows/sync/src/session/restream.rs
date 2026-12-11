//! A follower's views the host passes on: which, the chunks the host keeps of each, and those asked for.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bytes::Bytes;

use crate::chunk::Framed;
use crate::protocol::{Chunk, HostState, StreamRef};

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

/// The host's views passed on to a follower.
#[derive(Default)]
pub(super) struct Restreamed {
    pub(super) views: Vec<String>,
    /// The host's stream of each: another stream starts the view over.
    streams: HashMap<String, Option<StreamRef>>,
    /// The chunks the host keeps of each, by id.
    held: HashMap<String, BTreeMap<i64, Chunk>>,
    /// The chunks asked for, by view.
    asked: HashMap<String, BTreeSet<i64>>,
}

fn stream_of(host: Option<&HostState>, view: &str) -> Option<StreamRef> {
    host?.view(view)?.stream.clone()
}

impl Restreamed {
    /// The views passed on now: the others end.
    pub(super) fn offered(&mut self, views: Vec<String>, host: Option<&HostState>, sink: Option<&dyn Sink>) {
        for gone in self.views.iter().filter(|v| !views.contains(v)) {
            if let Some(sink) = sink {
                sink.ended(gone);
            }
        }
        self.views = views;
        let views = &self.views;
        self.streams.retain(|v, _| views.contains(v));
        self.held.retain(|v, _| views.contains(v));
        self.asked.retain(|v, _| views.contains(v));
        if host.is_some() {
            for view in views {
                self.streams.entry(view.clone()).or_insert_with(|| stream_of(host, view));
            }
        }
    }

    /// The host's state: a view passed on that plays another stream than before starts over.
    pub(super) fn host(&mut self, host: &HostState, sink: Option<&dyn Sink>) {
        for view in &self.views {
            let now = stream_of(Some(host), view);
            if self.streams.insert(view.clone(), now.clone()).is_some_and(|before| before != now) {
                self.held.remove(view);
                self.asked.remove(view);
                if let Some(sink) = sink {
                    sink.ended(view);
                }
            }
        }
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
        let held = self.held.entry(view.to_owned()).or_default();
        held.extend(chunks.iter().map(|c| (c.id, *c)));
        held.retain(|&id, _| id >= oldest);
        ids
    }

    /// A chunk's body: to the sink, when its view is still passed on.
    pub(super) fn arrived(&self, framed: Framed, sink: Option<&dyn Sink>) {
        let Some(chunk) = self.held.get(&framed.view).and_then(|held| held.get(&framed.id)) else { return };
        if let Some(sink) = sink {
            sink.chunk(&framed.view, *chunk, framed.body);
        }
    }

    pub(super) fn end(&mut self, sink: Option<&dyn Sink>) {
        self.offered(Vec::new(), None, sink);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::protocol::{MAIN, View};

    fn chunks(ids: impl IntoIterator<Item = i64>) -> Vec<Chunk> {
        ids.into_iter().map(|id| Chunk { id, duration: 2_000 }).collect()
    }

    #[test]
    fn a_follower_asks_from_a_little_behind_the_newest_then_for_each_new_chunk() {
        let mut restream = Restreamed::default();
        assert_eq!(restream.have(MAIN, &chunks([0, 2_000])), Vec::<i64>::new(), "not passed on");
        restream.offered(vec![MAIN.into()], None, None);
        let held = chunks((0..30).map(|i| i * 2_000));
        assert_eq!(restream.have(MAIN, &held), (19..30).map(|i| i * 2_000).collect::<Vec<_>>());
        assert_eq!(restream.have(MAIN, &held), Vec::<i64>::new());
        assert_eq!(restream.have(MAIN, &chunks((1..31).map(|i| i * 2_000))), [60_000]);
    }

    #[derive(Default)]
    struct Heard(Mutex<Vec<String>>);

    impl Sink for Heard {
        fn chunk(&self, view: &str, chunk: Chunk, body: Bytes) {
            self.0.lock().unwrap().push(format!("{view} {} {}", chunk.id, body.len()));
        }

        fn ended(&self, view: &str) {
            self.0.lock().unwrap().push(format!("{view} ended"));
        }
    }

    #[test]
    fn a_view_that_changes_channel_or_stops_being_passed_on_ends() {
        let heard = Heard::default();
        let view = |stream: Option<StreamRef>| View { id: MAIN.into(), stream, position: None, paused: false };
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = |stream| HostState { views: vec![view(stream)], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        restream.offered(vec![MAIN.into()], Some(&host(Some(tf1.clone()))), Some(&heard));
        restream.have(MAIN, &chunks([0]));
        restream.arrived(Framed { view: MAIN.into(), id: 0, body: Bytes::from_static(&[1, 2, 3]) }, Some(&heard));
        restream.arrived(Framed { view: MAIN.into(), id: 7, body: Bytes::from_static(&[1]) }, Some(&heard));
        restream.host(&host(Some(tf1)), Some(&heard));
        restream.host(&host(None), Some(&heard));
        assert!(restream.asked.is_empty());
        restream.end(Some(&heard));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0 3", "main ended", "main ended"]);
    }

    #[test]
    fn a_view_passed_on_before_the_host_s_first_state_keeps_going() {
        let heard = Heard::default();
        let tf1 = StreamRef { provider: "m3u".into(), channel: "tf1".into(), name: "TF1".into(), epg: None };
        let host = HostState { views: vec![View { id: MAIN.into(), stream: Some(tf1), position: None, paused: false }], main: Some(MAIN.into()), grid: None, at: 1 };
        let mut restream = Restreamed::default();
        restream.offered(vec![MAIN.into()], None, Some(&heard));
        assert_eq!(restream.have(MAIN, &chunks([0])), [0]);
        restream.host(&host, Some(&heard));
        restream.arrived(Framed { view: MAIN.into(), id: 0, body: Bytes::from_static(&[1]) }, Some(&heard));
        assert_eq!(*heard.0.lock().unwrap(), ["main 0 1"]);
    }
}
