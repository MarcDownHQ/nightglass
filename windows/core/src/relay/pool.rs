//! The last minute of a shared live view, as the relay fetched it: its HLS segments by the time of their first picture
//! on the broadcaster's clock, for the people watching together who cannot open the view themselves.

use std::collections::BTreeMap;
use std::sync::Mutex;

use bytes::Bytes;

use super::lock;

/// How much of a stream a pool keeps, on the broadcaster's clock.
pub const WINDOW_MS: i64 = 60_000;
/// And at most this many bytes of it.
pub const BYTES_MAX: usize = 128 << 20;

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
