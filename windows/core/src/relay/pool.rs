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
