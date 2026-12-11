//! A view the host of a watch-together passes on, played here as a live HLS stream on 127.0.0.1: its playlist lists
//! the segments that came from the host's pool, each dated on the broadcaster's clock.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Response, StatusCode};
use tokio::sync::Notify;
use url::Url;
use uuid::Uuid;

use super::pool::{BYTES_MAX, Held, SEGMENT_MAX, WINDOW_MS};
use super::{Body, RelayServer, StreamClock, first_pts, lock, status};
use crate::Result;

/// A segment that came after a gap waits this long for the ones before it.
const GAP_WAIT: Duration = Duration::from_secs(4);
/// A playlist asked for before any segment came waits this long for one.
const FIRST_WAIT: Duration = Duration::from_secs(15);
const PLAYLIST: &str = "index.m3u8";
/// Segments a feed lists or keeps waiting, at most.
const SEGMENTS_MAX: usize = 512;

/// What the relay serves of one view passed on: gone once the `Restream` is dropped.
#[derive(Default)]
pub(super) struct Feed {
    listed: Mutex<Listed>,
    clock: Mutex<StreamClock>,
    arrived: Notify,
}

#[derive(Default)]
struct Listed {
    /// The media sequence number of the first segment listed.
    first: u64,
    /// The discontinuities dropped off the front of the playlist.
    discontinuities: u64,
    segments: VecDeque<Segment>,
    /// Segments that came before the one listed before them, by id.
    waiting: BTreeMap<i64, (Held, Bytes, Instant)>,
    /// The bytes of the segments listed and waiting.
    bytes: usize,
}

struct Segment {
    held: Held,
    body: Bytes,
    /// Not right after the segment listed before it.
    gap: bool,
}

/// How far a segment may start from where the one before it ends and still follow it.
fn slack(held: &Held) -> i64 {
    i64::from(held.duration / 4).max(500)
}

impl Listed {
    fn push(&mut self, held: Held, body: Bytes, now: Instant) {
        if body.len() > SEGMENT_MAX || self.segments.back().is_some_and(|last| held.id <= last.held.id) {
            return;
        }
        self.bytes += body.len();
        if let Some((_, old, _)) = self.waiting.insert(held.id, (held, body, now)) {
            self.bytes -= old.len();
        }
        self.promote(now);
        self.trim();
    }

    /// Past `BYTES_MAX` or `SEGMENTS_MAX`, the furthest waiting segments go, then the oldest listed.
    fn trim(&mut self) {
        while self.bytes > BYTES_MAX || self.segments.len() + self.waiting.len() > SEGMENTS_MAX {
            if let Some((_, (_, gone, _))) = self.waiting.pop_last() {
                self.bytes -= gone.len();
            } else if self.segments.len() > 1 {
                self.drop_front();
            } else {
                break;
            }
        }
    }

    fn drop_front(&mut self) {
        if let Some(gone) = self.segments.pop_front() {
            self.bytes -= gone.body.len();
            if gone.gap {
                self.discontinuities += 1;
            }
            self.first += 1;
        }
    }

    /// Lists the waiting segments that follow the last one listed, or that waited long enough for the gap.
    fn promote(&mut self, now: Instant) {
        while let Some(entry) = self.waiting.first_entry() {
            let (held, _, since) = entry.get();
            let gap = match self.segments.back() {
                None => false,
                Some(last) => {
                    let end = last.held.id.saturating_add(i64::from(last.held.duration));
                    if held.id < end.saturating_sub(slack(held)) {
                        self.bytes -= entry.remove().1.len();
                        continue;
                    }
                    held.id > end.saturating_add(slack(held))
                }
            };
            if gap && now.duration_since(*since) < GAP_WAIT {
                break;
            }
            let (held, body, _) = entry.remove();
            self.segments.push_back(Segment { held, body, gap });
        }
        let Some(newest) = self.segments.back().map(|s| s.held.id) else { return };
        while self.segments.len() > 1 && self.segments.front().is_some_and(|s| s.held.id < newest.saturating_sub(WINDOW_MS)) {
            self.drop_front();
        }
    }

    fn playlist(&self) -> String {
        let target = self.segments.iter().map(|s| s.held.duration.div_ceil(1000)).max().unwrap_or(1).max(1);
        let mut out = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{target}\n#EXT-X-MEDIA-SEQUENCE:{}\n#EXT-X-DISCONTINUITY-SEQUENCE:{}\n",
            self.first, self.discontinuities
        );
        for segment in &self.segments {
            if segment.gap {
                out.push_str("#EXT-X-DISCONTINUITY\n");
            }
            let Held { id, duration } = segment.held;
            let _ = write!(out, "#EXT-X-PROGRAM-DATE-TIME:{}\n#EXTINF:{}.{:03},\n{id}.ts\n", date_time(id), duration / 1000, duration % 1000);
        }
        out
    }
}

/// `ms` since the epoch as an `EXT-X-PROGRAM-DATE-TIME`.
fn date_time(ms: i64) -> String {
    let (seconds, millis) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let (y, mo, d) = crate::xmltv::civil_from_days(seconds.div_euclid(86_400));
    let day = seconds.rem_euclid(86_400);
    format!("{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z", day / 3600, day % 3600 / 60, day % 60)
}

impl Feed {
    pub(super) fn new_load(&self) -> StreamClock {
        let clock = StreamClock::default();
        *lock(&self.clock) = clock.clone();
        clock
    }

    pub(super) async fn answer(&self, name: &str) -> Response<Body> {
        if name == PLAYLIST {
            return self.playlist().await;
        }
        let Some(id) = name.strip_suffix(".ts").and_then(|n| n.parse::<i64>().ok()) else { return status(StatusCode::NOT_FOUND) };
        let body = lock(&self.listed).segments.iter().find(|s| s.held.id == id).map(|s| s.body.clone());
        let Some(body) = body else { return status(StatusCode::NOT_FOUND) };
        if let Some(pts) = first_pts(&body) {
            let _ = lock(&self.clock).0.set(id.saturating_mul(1000).saturating_sub(pts));
        }
        answer(body, "video/mp2t")
    }

    async fn playlist(&self) -> Response<Body> {
        let deadline = tokio::time::Instant::now() + FIRST_WAIT;
        loop {
            let arrived = self.arrived.notified();
            let text = {
                let mut listed = lock(&self.listed);
                listed.promote(Instant::now());
                (!listed.segments.is_empty()).then(|| listed.playlist())
            };
            if let Some(text) = text {
                return answer(Bytes::from(text), "application/vnd.apple.mpegurl");
            }
            if tokio::time::timeout_at(deadline, arrived).await.is_err() {
                return status(StatusCode::SERVICE_UNAVAILABLE);
            }
        }
    }
}

fn answer(body: Bytes, content_type: &'static str) -> Response<Body> {
    let mut response = Response::new(Full::new(body).map_err(|e| match e {}).boxed_unsync());
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}

/// One view passed on to this app, which the player opens at `url`. Dropping it stops serving it.
pub struct Restream {
    server: RelayServer,
    token: String,
    feed: Arc<Feed>,
}

impl RelayServer {
    /// A live stream made of the segments given to what comes back.
    pub fn restream(&self) -> Restream {
        let token = Uuid::new_v4().simple().to_string();
        let feed = Arc::new(Feed::default());
        self.serve(token.clone(), super::Served::Restreamed(feed.clone()));
        Restream { server: self.clone(), token, feed }
    }
}

impl Restream {
    /// Where the player opens it.
    pub fn url(&self) -> impl Future<Output = Result<Url>> + Send + use<> {
        let (server, token) = (self.server.clone(), self.token.clone());
        async move {
            let port = server.port().await?;
            Url::parse(&format!("http://127.0.0.1:{port}/{token}/{PLAYLIST}")).map_err(|e| crate::IptvError::Network(format!("relay: {e}")))
        }
    }

    /// One segment of the view: listed once those before it came, or after a while without them.
    pub fn push(&self, held: Held, body: impl Into<Bytes>) {
        lock(&self.feed.listed).push(held, body.into(), Instant::now());
        self.feed.arrived.notify_waiters();
    }
}

impl Drop for Restream {
    fn drop(&mut self) {
        lock(&self.server.0.served).remove(&self.token);
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn held(id: i64) -> Held {
        Held { id, duration: 2_000 }
    }

    #[test]
    fn dates_are_written_as_hls_wants_them() {
        assert_eq!(date_time(60_250), "1970-01-01T00:01:00.250Z");
        assert_eq!(date_time(1_765_000_000_000), "2025-12-06T05:46:40.000Z");
    }

    #[test]
    fn segments_are_listed_in_order_and_a_late_one_fills_its_gap() {
        let now = Instant::now();
        let mut listed = Listed::default();
        listed.push(held(10_000), Bytes::from_static(b"a"), now);
        listed.push(held(14_000), Bytes::from_static(b"c"), now);
        assert_eq!(listed.segments.len(), 1, "the one after a gap waits");
        listed.push(held(12_000), Bytes::from_static(b"b"), now);
        assert_eq!(listed.segments.iter().map(|s| s.held.id).collect::<Vec<_>>(), [10_000, 12_000, 14_000]);
        assert!(listed.segments.iter().all(|s| !s.gap));
        listed.push(held(11_000), Bytes::from_static(b"x"), now);
        assert_eq!(listed.segments.len(), 3, "one older than the last listed is dropped");
    }

    #[test]
    fn a_gap_that_lasts_becomes_a_discontinuity() {
        let now = Instant::now();
        let mut listed = Listed::default();
        listed.push(held(10_000), Bytes::from_static(b"a"), now);
        listed.push(held(20_000), Bytes::from_static(b"b"), now);
        listed.promote(now + GAP_WAIT);
        let playlist = listed.playlist();
        assert!(playlist.contains("#EXT-X-DISCONTINUITY\n#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:00:20.000Z\n#EXTINF:2.000,\n20000.ts\n"), "{playlist}");
    }

    #[test]
    fn the_playlist_keeps_a_minute_and_counts_what_left() {
        let now = Instant::now();
        let mut listed = Listed::default();
        for i in 0..40 {
            listed.push(held(i * 2_000), Bytes::from_static(b"s"), now);
        }
        assert_eq!(listed.segments.front().map(|s| s.held.id), Some(18_000));
        assert_eq!(listed.first, 9);
        assert!(listed.playlist().starts_with("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:9\n#EXT-X-DISCONTINUITY-SEQUENCE:0\n"));
    }

    #[test]
    fn a_feed_keeps_at_most_its_bytes_and_segments() {
        let now = Instant::now();
        let mut listed = Listed::default();
        let big = Bytes::from(vec![0x47; SEGMENT_MAX]);
        for i in 0..8 {
            listed.push(held(i * 2_000), big.clone(), now);
        }
        assert_eq!(listed.bytes, BYTES_MAX);
        assert_eq!(listed.segments.front().map(|s| s.held.id), Some(8_000));
        assert_eq!(listed.first, 4);
        listed.push(held(16_000), Bytes::from(vec![0; SEGMENT_MAX + 1]), now);
        assert_eq!(listed.segments.len(), 4, "a segment too large is not kept");
        let mut listed = Listed::default();
        listed.push(Held { id: 0, duration: 0 }, Bytes::from_static(b"s"), now);
        for i in 0..2 * SEGMENTS_MAX {
            listed.push(Held { id: 10_000 + i as i64, duration: 0 }, Bytes::from_static(b"s"), now);
        }
        assert_eq!(listed.segments.len() + listed.waiting.len(), SEGMENTS_MAX);
        assert_eq!(listed.bytes, SEGMENTS_MAX);
    }
}
