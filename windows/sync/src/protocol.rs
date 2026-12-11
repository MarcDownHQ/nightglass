//! The messages on a sync channel, as JSON. Their version is the app offer (`nightglass-sync-v2`):
//! a change that an older peer would misread needs a new offer. Chunk bodies never travel here: see `chunk`.

use serde::{Deserialize, Serialize};

const DAY: i64 = 86_400_000;

/// The id of the host's main player.
pub const MAIN: &str = "main";

/// The id of multi-view tile `index` (its mpv instance, whatever its place in the grid).
#[must_use]
pub fn tile(index: usize) -> String {
    format!("tile{index}")
}

/// The index of a multi-view tile's id: `tile2` is 2.
#[must_use]
pub fn tile_index(id: &str) -> Option<usize> {
    id.strip_prefix("tile")?.parse().ok()
}

/// What opens the same channel in another copy of the app: the same channel of the same source type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamRef {
    /// The source type: `m3u`, `xtream`, `stalker` or a plugin's.
    pub provider: String,
    /// The channel's id in that source.
    pub channel: String,
    pub name: String,
    #[serde(default)]
    pub epg: Option<String>,
}

/// One picture the host shows. Times are milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Stable while the view exists: `MAIN` for the main player.
    pub id: String,
    /// Null when the view plays no live channel.
    pub stream: Option<StreamRef>,
    /// The picture on screen, on the broadcaster's clock (ms since the epoch); null when the stream has none.
    pub position: Option<i64>,
    pub paused: bool,
}

/// The host's multi-view: how many places its grid has and how they are sized. Its views are listed in the
/// grid's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    pub count: u8,
    /// The app's name for the sizes of the places (`equal`, ...).
    pub arrangement: String,
}

/// What the host shows, as the followers need it. A follower syncs the views it can show and skips
/// the others: one that shows a single picture follows the view with the sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostState {
    pub views: Vec<View>,
    /// The view with the sound.
    pub main: Option<String>,
    /// Absent while the host shows one picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
    /// The host's clock when the positions were on screen.
    pub at: i64,
}

impl HostState {
    #[must_use]
    pub fn view(&self, id: &str) -> Option<&View> {
        self.views.iter().find(|v| v.id == id)
    }

    #[must_use]
    pub fn main_view(&self) -> Option<&View> {
        self.view(self.main.as_deref()?)
    }

    /// Where `view` is at `host_now` on the host's clock.
    #[must_use]
    pub fn position_at(&self, view: &View, host_now: i64) -> Option<i64> {
        let position = view.position?;
        Some(if view.paused { position } else { position.saturating_add(host_now.saturating_sub(self.at)) })
    }

    /// Whether a host could have sent this at `host_now` (None while unknown), with the wall clock at `wall_now`: no
    /// time before its start or a day away, no picture before 1970 or a day ahead. Anything else is dropped.
    #[must_use]
    pub fn plausible(&self, host_now: Option<i64>, wall_now: i64) -> bool {
        self.at >= 0
            && host_now.is_none_or(|now| now.saturating_sub(self.at).saturating_abs() <= DAY)
            && self.views.iter().filter_map(|v| v.position).all(|p| p >= 0 && p <= wall_now.saturating_add(DAY))
    }
}

/// One piece of a view's stream that the host keeps: an HLS segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    /// When its first picture was on screen, on the broadcaster's clock (ms since the epoch): it names the chunk.
    pub id: i64,
    /// Milliseconds.
    pub duration: u32,
}

/// At most this many chunks in one `Have` or `Keeps`.
pub const HAVE_MAX: usize = 512;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Message {
    /// Host to follower, every second and at once on a pause, a jump or another channel.
    State(HostState),
    /// Follower to host: `sent` on the follower's clock.
    Ping { id: u32, sent: i64 },
    /// Host to follower: `host` is the host's clock when it answered.
    Pong { id: u32, sent: i64, host: i64 },
    /// Follower to host: the host's views it cannot open itself, all of them; an empty list takes them back.
    Missing { views: Vec<String> },
    /// Host to follower: those of its missing views the host passes on, all of them; an empty list ends them.
    Restream { views: Vec<String> },
    /// Host to follower: the chunks it keeps of a view it passes on, oldest first.
    Have { view: String, chunks: Vec<Chunk> },
    /// Follower to host: one chunk of a view it passes on, sent back on a stream of its own.
    Want { view: String, chunk: i64 },
    /// Follower to host: the chunks its relay keeps of a host's view it plays itself, oldest first; an empty list takes
    /// the view back.
    Keeps { view: String, chunks: Vec<Chunk> },
    /// Follower to host: one chunk its relay could not fetch in time of a host's view it plays itself, sent back on a
    /// stream of its own once another member had it.
    Lacks { view: String, chunk: i64 },
    /// Host to follower: one chunk the follower keeps, for another member, sent back on a stream of its own.
    Lend { view: String, chunk: i64 },
    /// Follower to host: the fingerprint of a chunk its relay keeps of a host's view it plays itself, the newest. Members
    /// whose fingerprints of the same chunk differ play different renditions and never repair each other.
    Print { view: String, chunk: i64, hash: u64 },
}

impl Message {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// None for a message this version does not know: a newer peer's, skipped.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn messages_are_tagged_json() {
        let tf1 = StreamRef { provider: "m3u".into(), channel: "7".into(), name: "TF1".into(), epg: None };
        let view = View { id: MAIN.into(), stream: Some(tf1), position: Some(5_000), paused: false };
        let state = Message::State(HostState { views: vec![view], main: Some(MAIN.into()), grid: None, at: 42 });
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            json!({"type": "state", "views": [{"id": "main", "stream": {"provider": "m3u", "channel": "7", "name": "TF1", "epg": null}, "position": 5000, "paused": false}], "main": "main", "at": 42})
        );
        assert_eq!(Message::decode(&state.encode()), Some(state));
        let pong = Message::Pong { id: 3, sent: 10, host: 20 };
        assert_eq!(serde_json::to_value(&pong).unwrap(), json!({"type": "pong", "id": 3, "sent": 10, "host": 20}));
        assert_eq!(Message::decode(br#"{"type":"ping","id":1,"sent":7}"#), Some(Message::Ping { id: 1, sent: 7 }));
    }

    #[test]
    fn a_state_with_a_malformed_stream_is_skipped() {
        let bad = br#"{"type":"state","views":[{"id":"main","stream":{"provider":"m3u","channel":"7"},"position":1,"paused":false}],"main":"main","at":1}"#;
        assert_eq!(Message::decode(bad), None);
        let good = br#"{"type":"state","views":[{"id":"main","stream":{"provider":"m3u","channel":"7","name":"TF1","logo":"x"},"position":1,"paused":false}],"main":"main","at":1}"#;
        assert!(Message::decode(good).is_some());
    }

    #[test]
    fn a_multi_view_host_sends_its_grid_and_a_single_picture_none() {
        let grid = Grid { count: 4, arrangement: "focus".into() };
        let view = |i| View { id: tile(i), stream: None, position: None, paused: false };
        let state = Message::State(HostState { views: vec![view(2), view(0)], main: Some(tile(0)), grid: Some(grid), at: 1 });
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["grid"], json!({"count": 4, "arrangement": "focus"}));
        assert_eq!(json["views"][0]["id"], "tile2");
        assert_eq!(Message::decode(&state.encode()), Some(state));
        let single = br#"{"type":"state","views":[],"main":null,"at":1}"#;
        let Some(Message::State(single)) = Message::decode(single) else { panic!("not a state") };
        assert_eq!(single.grid, None);
        assert!(serde_json::to_value(Message::State(single)).unwrap().get("grid").is_none());
        assert_eq!(tile_index("tile3"), Some(3));
        assert_eq!(tile_index(MAIN), None);
        assert_eq!(tile_index("tilex"), None);
    }

    #[test]
    fn restream_messages_are_tagged_json() {
        let missing = Message::Missing { views: vec![MAIN.into(), tile(2)] };
        assert_eq!(serde_json::to_value(&missing).unwrap(), json!({"type": "missing", "views": ["main", "tile2"]}));
        let restream = Message::Restream { views: vec![tile(2)] };
        assert_eq!(serde_json::to_value(&restream).unwrap(), json!({"type": "restream", "views": ["tile2"]}));
        let have = Message::Have { view: MAIN.into(), chunks: vec![Chunk { id: 1_765_000_000_000, duration: 6_000 }] };
        assert_eq!(serde_json::to_value(&have).unwrap(), json!({"type": "have", "view": "main", "chunks": [{"id": 1_765_000_000_000_i64, "duration": 6000}]}));
        let want = Message::Want { view: MAIN.into(), chunk: 1_765_000_000_000 };
        assert_eq!(serde_json::to_value(&want).unwrap(), json!({"type": "want", "view": "main", "chunk": 1_765_000_000_000_i64}));
        let print = Message::Print { view: MAIN.into(), chunk: 1_765_000_000_000, hash: u64::MAX };
        assert_eq!(serde_json::to_value(&print).unwrap(), json!({"type": "print", "view": "main", "chunk": 1_765_000_000_000_i64, "hash": u64::MAX}));
        let keeps = Message::Keeps { view: MAIN.into(), chunks: Vec::new() };
        assert_eq!(serde_json::to_value(&keeps).unwrap(), json!({"type": "keeps", "view": "main", "chunks": []}));
        let lacks = Message::Lacks { view: MAIN.into(), chunk: 1 };
        assert_eq!(serde_json::to_value(&lacks).unwrap(), json!({"type": "lacks", "view": "main", "chunk": 1}));
        let lend = Message::Lend { view: MAIN.into(), chunk: 1 };
        assert_eq!(serde_json::to_value(&lend).unwrap(), json!({"type": "lend", "view": "main", "chunk": 1}));
        for message in [missing, restream, have, want, print, keeps, lacks, lend] {
            assert_eq!(Message::decode(&message.encode()), Some(message));
        }
    }

    #[test]
    fn a_full_have_stays_under_the_message_limit() {
        let chunks = vec![Chunk { id: i64::MAX, duration: u32::MAX }; HAVE_MAX];
        let have = Message::Have { view: tile(3), chunks };
        assert!(have.encode().len() < wyrmyon_link::MAX_MESSAGE);
    }

    #[test]
    fn an_unknown_message_is_skipped() {
        assert_eq!(Message::decode(br#"{"type":"chat","text":"hi"}"#), None);
        assert_eq!(Message::decode(b"not json"), None);
    }

    #[test]
    fn a_newer_host_s_fields_and_views_are_read_past() {
        let bytes = br#"{"type":"state","views":[{"id":"tile-1","stream":null,"position":null,"paused":false,"volume":0},{"id":"main","stream":null,"position":7,"paused":true}],"main":"main","layout":"grid","at":1}"#;
        let Some(Message::State(state)) = Message::decode(bytes) else { panic!("not a state") };
        assert_eq!(state.main_view().map(|v| v.position), Some(Some(7)));
        assert!(state.view("tile-1").is_some());
        assert_eq!(HostState { main: None, ..state }.main_view(), None);
    }

    #[test]
    fn absurd_times_are_not_plausible_and_never_overflow() {
        let view = |position| View { id: MAIN.into(), stream: None, position: Some(position), paused: false };
        let state = |at, position| HostState { views: vec![view(position)], main: Some(MAIN.into()), grid: None, at };
        let wall = 1_765_000_000_000;
        assert!(state(5_000, wall).plausible(Some(6_000), wall));
        assert!(state(5_000, wall).plausible(None, wall));
        assert!(!state(-1, wall).plausible(None, wall));
        assert!(!state(i64::MAX, wall).plausible(Some(0), wall));
        assert!(!state(5_000, -3).plausible(None, wall));
        assert!(!state(5_000, i64::MAX).plausible(None, wall));
        let s = state(i64::MIN, i64::MAX);
        assert_eq!(s.position_at(&s.views[0], i64::MAX), Some(i64::MAX));
    }

    #[test]
    fn the_position_runs_on_while_playing_and_stays_while_paused() {
        let playing = View { id: MAIN.into(), stream: None, position: Some(1_000), paused: false };
        let state = HostState { views: vec![], main: None, grid: None, at: 100 };
        assert_eq!(state.position_at(&playing, 600), Some(1_500));
        let paused = View { paused: true, ..playing.clone() };
        assert_eq!(state.position_at(&paused, 600), Some(1_000));
        assert_eq!(state.position_at(&View { position: None, ..playing }, 600), None);
    }
}
