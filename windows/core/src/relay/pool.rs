//! The last minute of a shared live view, as the relay fetched it: its HLS segments by the time of their first picture
//! on the broadcaster's clock, for the people watching together who cannot open the view themselves. What is never
//! pooled is decided here: `poolable` for a playback, `Pooling::list` for a playlist and its segments.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use tokio::sync::Notify;
use url::Url;

use super::pull_hls::Listing;
use super::{hls, lock};
use crate::Playback;

/// How much of a stream a pool keeps, on the broadcaster's clock.
pub const WINDOW_MS: i64 = 60_000;
/// And at most this many bytes of it.
pub const BYTES_MAX: usize = 128 << 20;
/// A segment larger than this is not kept: no segment of a live channel comes near, and a follower refuses one.
pub const SEGMENT_MAX: usize = 32 << 20;
/// What a player needs buffered past where it is: a segment that would come later is asked of the group.
const BUFFER_MS: i64 = 2_000;
/// A player's position older than this no longer says when it needs a segment.
const PLAYHEAD_FRESH: Duration = Duration::from_secs(10);
/// The longest a segment's fetch is waited for before the group is asked.
const PATIENCE_MAX_MS: i64 = 30_000;

/// Whether the relay may keep `playback` for the people watching together: a clear http(s) stream with no tracks
/// of its own. Its playlists then decide (`Pooling::list`).
#[must_use]
pub fn poolable(playback: &Playback) -> bool {
    playback.drm.is_none() && playback.tracks.is_empty() && matches!(playback.url.scheme(), "http" | "https")
}

/// Whether a relayed view keeps its last minute in a pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sharing {
    #[default]
    Off,
    /// The provider lets it be passed on: it is pooled when `poolable`.
    Allowed,
}

/// One segment, named by when its first picture was on screen (ms since the epoch on the broadcaster's clock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: i64,
    /// Milliseconds.
    pub duration: u32,
}

/// The segments kept of one relayed stream. Never made for a protected or decoded one.
#[derive(Default)]
pub struct Pool {
    kept: Mutex<Kept>,
    /// Wakes those waiting for a segment, each time one is kept.
    arrived: Notify,
    /// Where its player last said it was, on the broadcaster's clock, and when.
    playhead: Mutex<Option<(i64, Instant)>>,
}

#[derive(Default)]
struct Kept {
    /// The duration, body and fingerprint of each, by id.
    chunks: BTreeMap<i64, (u32, Bytes, u64)>,
    bytes: usize,
}

impl Pool {
    /// Keeps `body`; what falls out of the window, or past the bytes kept, goes, oldest first.
    pub fn keep(&self, held: Held, body: Bytes) {
        if body.is_empty() || body.len() > BYTES_MAX {
            return;
        }
        let print = fingerprint(&body);
        let mut kept = lock(&self.kept);
        kept.bytes += body.len();
        if let Some((_, old, _)) = kept.chunks.insert(held.id, (held.duration, body, print)) {
            kept.bytes -= old.len();
        }
        let Some(&newest) = kept.chunks.keys().next_back() else { return };
        while let Some((&oldest, _)) = kept.chunks.first_key_value() {
            if oldest >= newest.saturating_sub(WINDOW_MS) && kept.bytes <= BYTES_MAX {
                break;
            }
            if let Some((_, (_, gone, _))) = kept.chunks.pop_first() {
                kept.bytes -= gone.len();
            }
        }
        drop(kept);
        self.arrived.notify_waiters();
    }

    /// Segment `id`, once kept: fetched by the relay, or sent by the group.
    pub async fn wait(&self, id: i64) -> Bytes {
        loop {
            let arrived = self.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            if let Some(body) = self.chunk(id) {
                return body;
            }
            arrived.await;
        }
    }

    /// Where its player is now, on the broadcaster's clock.
    pub fn playhead(&self, at: i64) {
        *lock(&self.playhead) = Some((at, Instant::now()));
    }

    /// How long the fetch of `held` may take before the group is asked for it: until the player would come within
    /// `BUFFER_MS` of it, by where it last said it was; the segment's own length while that is unknown.
    pub fn patience(&self, held: Held) -> Duration {
        let left = match *lock(&self.playhead) {
            Some((at, when)) if when.elapsed() < PLAYHEAD_FRESH => {
                let now = at.saturating_add(i64::try_from(when.elapsed().as_millis()).unwrap_or(i64::MAX));
                held.id.saturating_sub(now).saturating_sub(BUFFER_MS)
            }
            _ => i64::from(held.duration),
        };
        Duration::from_millis(u64::try_from(left.clamp(0, PATIENCE_MAX_MS)).unwrap_or(0))
    }

    /// Oldest first.
    pub fn chunks(&self) -> Vec<Held> {
        lock(&self.kept).chunks.iter().map(|(&id, &(duration, ..))| Held { id, duration }).collect()
    }

    pub fn chunk(&self, id: i64) -> Option<Bytes> {
        lock(&self.kept).chunks.get(&id).map(|(_, body, _)| body.clone())
    }

    /// Segment `id`'s fingerprint: the same for the same rendition of a channel, whoever fetched it.
    pub fn print(&self, id: i64) -> Option<u64> {
        lock(&self.kept).chunks.get(&id).map(|&(.., print)| print)
    }

    pub fn bytes(&self) -> usize {
        lock(&self.kept).bytes
    }

    /// Lets go of everything kept: the view is no longer played.
    pub fn clear(&self) {
        *lock(&self.kept) = Kept::default();
    }
}

/// FNV-1a, 64 bits: the same on every machine and in every version.
fn fingerprint(body: &[u8]) -> u64 {
    body.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

impl Held {
    /// A segment dated `date` and `length` long, both in microseconds.
    fn of_micros(date: i64, length: i64) -> Self {
        Held { id: date.div_euclid(1000), duration: u32::try_from(length.div_euclid(1000)).unwrap_or(0) }
    }
}

/// A shared view's pool, and the segments its playlists named that the pool can keep, by number.
#[derive(Default)]
pub(super) struct Pooling {
    pub(super) pool: Arc<Pool>,
    listed: Mutex<BTreeMap<usize, Held>>,
    /// Its master playlist names renditions of their own, whose segments share the dates of the variant's.
    renditions: AtomicBool,
}

/// A playlist whose segments are encrypted.
fn keyed(playlist: &str) -> bool {
    playlist.lines().any(|l| l.starts_with("#EXT-X-KEY:") && hls::attribute(l, "METHOD").is_none_or(|m| !m.eq_ignore_ascii_case("NONE")))
}

impl Pooling {
    /// Notes the segments of `listing` a pool keeps: those of a live, clear playlist with no renditions of their own
    /// (`master`) that are whole segments with a date in `dates` (microseconds), numbered by `number`. At most `kept`
    /// are remembered, the newest.
    pub(super) fn list(&self, listing: &Listing, playlist: &str, dates: &HashMap<&Url, i64>, kept: usize, mut number: impl FnMut(&Url) -> usize) {
        if !listing.live || keyed(playlist) || self.renditions.load(Ordering::Relaxed) {
            return;
        }
        let named: Vec<(usize, Held)> = listing
            .segments
            .iter()
            .filter(|s| s.range.is_none() && s.init.is_none() && !s.gap)
            .filter_map(|s| Some((number(&s.url), Held::of_micros(*dates.get(&s.url)?, s.length))))
            .collect();
        let mut listed = lock(&self.listed);
        listed.extend(named);
        while listed.len() > kept {
            listed.pop_first();
        }
    }

    /// Notes a playlist that names renditions of their own (`EXT-X-MEDIA` with a `URI`): nothing of the stream is kept
    /// from then on.
    pub(super) fn master(&self, playlist: &str) {
        if playlist.lines().any(|l| l.starts_with("#EXT-X-MEDIA:") && hls::attribute(l, "URI").is_some()) {
            self.renditions.store(true, Ordering::Relaxed);
            lock(&self.listed).clear();
            self.pool.clear();
        }
    }

    /// What segment `number` is kept as, once fetched whole.
    pub(super) fn held(&self, number: usize) -> Option<Held> {
        lock(&self.listed).get(&number).copied()
    }
}

/// A segment's body gathered as it passes: whole at its end, or once its announced length came.
pub(super) struct Collector {
    /// None once it went past `SEGMENT_MAX`, or was handed over.
    buf: Option<Vec<u8>>,
    length: Option<usize>,
}

impl Collector {
    pub(super) fn new(length: Option<usize>) -> Self {
        Self { buf: Some(Vec::new()), length }
    }

    /// The body, once these bytes complete its announced length.
    pub(super) fn push(&mut self, data: &[u8]) -> Option<Bytes> {
        let buf = self.buf.as_mut()?;
        if buf.len() + data.len() > SEGMENT_MAX {
            self.buf = None;
            return None;
        }
        buf.extend_from_slice(data);
        self.buf.take_if(|buf| Some(buf.len()) == self.length).map(Bytes::from)
    }

    /// The body at its end, when not handed over already.
    pub(super) fn finish(self) -> Option<Bytes> {
        self.buf.map(Bytes::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(id: i64) -> Held {
        Held { id, duration: 2_000 }
    }

    #[test]
    fn a_pool_keeps_the_last_minute_oldest_first() {
        let pool = Pool::default();
        for i in (0..40).rev() {
            pool.keep(held(i * 2_000), Bytes::from(vec![0x47; 10]));
        }
        let ids: Vec<i64> = pool.chunks().iter().map(|h| h.id).collect();
        assert_eq!(ids, (9..40).map(|i| i * 2_000).collect::<Vec<_>>(), "what came late and out of the window went at once");
        pool.keep(held(80_000), Bytes::from(vec![0x47; 10]));
        let ids: Vec<i64> = pool.chunks().iter().map(|h| h.id).collect();
        assert_eq!(ids.first(), Some(&20_000));
        assert_eq!(ids.last(), Some(&80_000));
        assert_eq!(pool.bytes(), ids.len() * 10);
        assert_eq!(pool.chunk(18_000), None);
        assert_eq!(pool.chunk(20_000).as_deref(), Some(&[0x47; 10][..]));
    }

    #[test]
    fn a_pool_keeps_at_most_its_bytes_and_a_segment_kept_twice_counts_once() {
        let pool = Pool::default();
        let big = BYTES_MAX / 3 + 1;
        for i in 0..3 {
            pool.keep(held(i * 2_000), Bytes::from(vec![0; big]));
        }
        assert_eq!(pool.chunks().iter().map(|h| h.id).collect::<Vec<_>>(), [2_000, 4_000]);
        pool.keep(held(4_000), Bytes::from(vec![0; 10]));
        assert_eq!(pool.bytes(), big + 10);
        pool.keep(held(6_000), Bytes::new());
        pool.keep(held(8_000), Bytes::from(vec![0; BYTES_MAX + 1]));
        assert_eq!(pool.chunks().len(), 2, "nothing kept of an empty or oversized segment");
        pool.clear();
        assert_eq!((pool.chunks().len(), pool.bytes()), (0, 0));
    }

    #[test]
    fn only_a_clear_http_stream_without_tracks_is_poolable() {
        let playback = |url: &str| Playback::from(Url::parse(url).unwrap());
        assert!(poolable(&playback("https://s.test/live.m3u8")));
        assert!(poolable(&playback("http://s.test/live.m3u8")));
        assert!(!poolable(&playback("rtmp://s.test/live")));
        let track = crate::Track { url: Url::parse("https://s.test/audio.m3u8").unwrap(), language: None, title: None };
        assert!(!poolable(&Playback { tracks: vec![track], ..playback("https://s.test/live.m3u8") }));
        let drm = crate::Drm { key_system: crate::KeySystem::Widevine, manifest: crate::Manifest::Dash, certificate: None, pssh: None, context: String::new() };
        assert!(!poolable(&Playback { drm: Some(drm), ..playback("https://s.test/live.mpd") }));
    }

    #[test]
    fn a_collector_hands_the_body_over_once_its_length_came_or_at_its_end() {
        let mut announced = Collector::new(Some(6));
        assert_eq!(announced.push(b"abc"), None);
        assert_eq!(announced.push(b"def").as_deref(), Some(&b"abcdef"[..]), "whole before the body's end");
        assert_eq!(announced.push(b""), None);
        assert_eq!(announced.finish(), None, "handed over once");

        let mut unannounced = Collector::new(None);
        assert_eq!(unannounced.push(b"abc"), None);
        assert_eq!(unannounced.finish().as_deref(), Some(&b"abc"[..]));
    }

    #[test]
    fn a_collector_drops_a_segment_past_its_cap() {
        let mut collector = Collector::new(None);
        assert_eq!(collector.push(&vec![0; SEGMENT_MAX]), None);
        assert_eq!(collector.push(b"x"), None);
        assert_eq!(collector.finish(), None);
    }

    const PLAYLIST: &str = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-PROGRAM-DATE-TIME:2026-12-08T20:00:00.000Z\n#EXTINF:5.005,\na.ts\n#EXTINF:5.005,\nb.ts\n";

    /// The segments `pooling` notes of `playlist`, by number, numbered in the order they are met.
    fn listed(playlist: &str) -> Vec<(usize, Held)> {
        let base = Url::parse("http://s.test/live/index.m3u8").unwrap();
        let listing = super::super::pull_hls::listing(playlist, &base);
        let dates: HashMap<&Url, i64> = super::super::pull_hls::dates(&listing).into_iter().collect();
        let pooling = Pooling::default();
        let mut seen = Vec::new();
        pooling.list(&listing, playlist, &dates, 8, |url| {
            seen.push(url.clone());
            seen.len() - 1
        });
        (0..seen.len()).filter_map(|n| Some((n, pooling.held(n)?))).collect()
    }

    #[test]
    fn a_live_clear_playlist_lists_its_dated_segments_by_their_first_picture() {
        assert_eq!(listed(PLAYLIST), [(0, Held { id: 1_796_760_000_000, duration: 5_005 }), (1, Held { id: 1_796_760_005_005, duration: 5_005 })]);
        let clear_key = PLAYLIST.replace("#EXT-X-PROGRAM-DATE-TIME", "#EXT-X-KEY:METHOD=NONE\n#EXT-X-PROGRAM-DATE-TIME");
        assert_eq!(listed(&clear_key).len(), 2, "METHOD=NONE encrypts nothing");
    }

    #[test]
    fn an_encrypted_ended_or_cut_playlist_lists_nothing_a_pool_could_not_pass_on() {
        let keyed = PLAYLIST.replace("#EXT-X-PROGRAM-DATE-TIME", "#EXT-X-KEY:METHOD=AES-128,URI=\"k.bin\"\n#EXT-X-PROGRAM-DATE-TIME");
        assert!(listed(&keyed).is_empty());
        assert!(listed(&format!("{PLAYLIST}#EXT-X-ENDLIST\n")).is_empty());
        let ranged = PLAYLIST.replace("#EXTINF:5.005,\nb.ts", "#EXTINF:5.005,\n#EXT-X-BYTERANGE:1000@0\nb.ts");
        assert_eq!(listed(&ranged).iter().map(|(_, h)| h.id).collect::<Vec<_>>(), [1_796_760_000_000], "a part of a file is not a segment");
    }

    #[test]
    fn a_pooling_remembers_the_newest_segments_it_listed() {
        let base = Url::parse("http://s.test/live/index.m3u8").unwrap();
        let listing = super::super::pull_hls::listing(PLAYLIST, &base);
        let dates: HashMap<&Url, i64> = super::super::pull_hls::dates(&listing).into_iter().collect();
        let pooling = Pooling::default();
        let mut next = 0;
        for _ in 0..3 {
            pooling.list(&listing, PLAYLIST, &dates, 3, |_| {
                next += 1;
                next
            });
        }
        assert_eq!((1..=6).filter(|&n| pooling.held(n).is_some()).collect::<Vec<_>>(), [4, 5, 6]);
    }

    #[test]
    fn a_stream_with_renditions_of_its_own_is_not_pooled() {
        let base = Url::parse("http://s.test/live/index.m3u8").unwrap();
        let listing = super::super::pull_hls::listing(PLAYLIST, &base);
        let dates: HashMap<&Url, i64> = super::super::pull_hls::dates(&listing).into_iter().collect();
        let pooling = Pooling::default();
        pooling.master("#EXTM3U\n#EXT-X-MEDIA:TYPE=CLOSED-CAPTIONS,GROUP-ID=\"cc\",NAME=\"en\",INSTREAM-ID=\"CC1\"\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n");
        pooling.list(&listing, PLAYLIST, &dates, 8, |_| 0);
        assert!(pooling.held(0).is_some(), "captions in the picture are no rendition of their own");
        pooling.pool.keep(held(0), Bytes::from_static(b"v"));
        pooling.master("#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"fr\",URI=\"fr.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,AUDIO=\"a\"\nv.m3u8\n");
        assert!(pooling.held(0).is_none());
        assert_eq!(pooling.pool.bytes(), 0);
        pooling.list(&listing, PLAYLIST, &dates, 8, |_| 0);
        assert!(pooling.held(0).is_none());
    }

    #[test]
    fn a_fingerprint_is_the_same_for_the_same_segment_only() {
        let pool = Pool::default();
        pool.keep(held(0), Bytes::from_static(b"segment"));
        pool.keep(held(2_000), Bytes::from_static(b"segment"));
        pool.keep(held(4_000), Bytes::from_static(b"segmenT"));
        assert_eq!(pool.print(0), pool.print(2_000));
        assert_ne!(pool.print(0), pool.print(4_000));
        assert_eq!(pool.print(6_000), None);
        assert_eq!(fingerprint(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fingerprint(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[tokio::test]
    async fn a_wait_ends_once_the_segment_is_kept() {
        let pool = Arc::new(Pool::default());
        let waiting = tokio::spawn({
            let pool = pool.clone();
            async move { pool.wait(2_000).await }
        });
        tokio::task::yield_now().await;
        pool.keep(held(0), Bytes::from_static(b"other"));
        pool.keep(held(2_000), Bytes::from_static(b"wanted"));
        assert_eq!(waiting.await.unwrap(), Bytes::from_static(b"wanted"));
        assert_eq!(pool.wait(0).await, Bytes::from_static(b"other"), "kept already");
    }

    #[test]
    fn the_group_is_asked_once_the_player_would_come_within_its_buffer() {
        let pool = Pool::default();
        assert_eq!(pool.patience(held(10_000)), Duration::from_millis(2_000), "the segment's length, the player unknown");
        pool.playhead(0);
        let patience = pool.patience(held(10_000));
        assert!(patience <= Duration::from_millis(8_000) && patience > Duration::from_millis(7_000), "{patience:?}");
        assert_eq!(pool.patience(held(1_000)), Duration::ZERO, "already within the buffer");
        assert_eq!(pool.patience(held(3_600_000)), Duration::from_millis(PATIENCE_MAX_MS as u64), "at most");
        *lock(&pool.playhead) = Some((0, Instant::now() - PLAYHEAD_FRESH));
        assert_eq!(pool.patience(held(10_000)), Duration::from_millis(2_000), "a stale position");
    }
}
