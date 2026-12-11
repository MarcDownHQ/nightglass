//! The last minute of a shared live view, as the relay fetched it: its HLS segments by the time of their first picture
//! on the broadcaster's clock, for the people watching together who cannot open the view themselves. What is never
//! pooled is decided here: `poolable` for a playback, `Pooling::list` for a playlist and its segments.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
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
pub struct Pool(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    chunks: BTreeMap<i64, (u32, Bytes)>,
    bytes: usize,
}

impl Pool {
    /// Keeps `body`; what falls out of the window, or past the bytes kept, goes, oldest first.
    pub fn keep(&self, held: Held, body: Bytes) {
        if body.is_empty() || body.len() > BYTES_MAX {
            return;
        }
        let mut kept = lock(&self.0);
        kept.bytes += body.len();
        if let Some((_, old)) = kept.chunks.insert(held.id, (held.duration, body)) {
            kept.bytes -= old.len();
        }
        let Some(&newest) = kept.chunks.keys().next_back() else { return };
        while let Some((&oldest, _)) = kept.chunks.first_key_value() {
            if oldest >= newest.saturating_sub(WINDOW_MS) && kept.bytes <= BYTES_MAX {
                break;
            }
            if let Some((_, (_, gone))) = kept.chunks.pop_first() {
                kept.bytes -= gone.len();
            }
        }
    }

    /// Oldest first.
    pub fn chunks(&self) -> Vec<Held> {
        lock(&self.0).chunks.iter().map(|(&id, &(duration, _))| Held { id, duration }).collect()
    }

    pub fn chunk(&self, id: i64) -> Option<Bytes> {
        lock(&self.0).chunks.get(&id).map(|(_, body)| body.clone())
    }

    pub fn bytes(&self) -> usize {
        lock(&self.0).bytes
    }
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
}

/// A playlist whose segments are encrypted.
fn keyed(playlist: &str) -> bool {
    playlist.lines().any(|l| l.starts_with("#EXT-X-KEY:") && hls::attribute(l, "METHOD").is_none_or(|m| !m.eq_ignore_ascii_case("NONE")))
}

impl Pooling {
    /// Notes the segments of `listing` a pool keeps: those of a live, clear playlist that are whole segments with a
    /// date in `dates` (microseconds), numbered by `number`. At most `kept` are remembered, the newest.
    pub(super) fn list(&self, listing: &Listing, playlist: &str, dates: &HashMap<&Url, i64>, kept: usize, mut number: impl FnMut(&Url) -> usize) {
        if !listing.live || keyed(playlist) {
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
    }
}
