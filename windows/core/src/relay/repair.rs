//! While people watch together, a shared view's segment its server fails or sends too late is asked of the group too,
//! and the first whole answer is served.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Response, StatusCode};
use tokio::sync::Notify;

use super::{Body, Fetch, Held, Pool, Session, pool, status};
use crate::{Http, IptvError, Result};

/// A shared view's segment that failed is fetched again after this long, while the group is asked for it.
const REFETCH_AFTER: Duration = Duration::from_millis(500);
/// A segment the group has not sent back after this long is asked of it again: nobody may have kept it yet.
const ASK_AGAIN: Duration = Duration::from_secs(2);
/// A shared view's segment that neither its server nor the group sent within this long is a failure for the player.
const REPAIR_FOR: Duration = Duration::from_secs(30);
/// What a player needs buffered past where it is: a segment that would come later is asked of the group.
const BUFFER_MS: i64 = 2_000;
/// A player's position older than this no longer says when it needs a segment.
const PLAYHEAD_FRESH: Duration = Duration::from_secs(10);
/// The longest a segment's fetch is waited for before the group is asked.
const PATIENCE_MAX_MS: i64 = 30_000;

/// The people watching together, as a relay asks them for a segment of a shared view it could not fetch in time.
pub trait Repair: Send + Sync + 'static {
    /// Asks for `held` of the stream the relay serves under `token`: whoever sends it back keeps it in that stream's
    /// pool.
    fn want(&self, token: &str, held: Held);
}

/// A shared view's segment while people watch together, fetched whole: fetched again after a failure, and asked of the
/// group once a fetch failed or would come too late for the player. The first whole body is served.
pub(super) async fn repaired(http: &Http, session: &Session, fetch: &Fetch<'_>, (pool, held): (Arc<Pool>, Held), repair: Arc<dyn Repair>) -> Response<Body> {
    let failed = Notify::new();
    let fetched = async {
        loop {
            match whole(http, session, fetch).await {
                Ok(fetched) => break fetched,
                Err(e) => {
                    log::info!("relay: {e}: asked of the group, and again");
                    failed.notify_one();
                    tokio::time::sleep(REFETCH_AFTER).await;
                }
            }
        }
    };
    let group = async {
        tokio::select! {
            () = tokio::time::sleep(patience(pool.played(), held)) => {}
            () = failed.notified() => {}
        }
        loop {
            repair.want(fetch.token, held);
            if let Ok(body) = tokio::time::timeout(ASK_AGAIN, pool.wait(held.id)).await {
                break body;
            }
        }
    };
    let (content_type, body) = tokio::select! {
        (content_type, body) = fetched => {
            pool.keep(held, body.clone());
            (content_type, body)
        }
        body = group => {
            session.set_clock(fetch.date, &body);
            (None, body)
        }
        () = tokio::time::sleep(REPAIR_FOR) => return status(StatusCode::BAD_GATEWAY),
    };
    let mut response = Response::new(Full::new(body).map_err(|e| match e {}).boxed_unsync());
    if let Some(content_type) = content_type {
        response.headers_mut().insert(CONTENT_TYPE, content_type);
    }
    response
}

/// How long the fetch of `held` may take before the group is asked for it: until the player would come within
/// `BUFFER_MS` of it, by where it last said it was (`played`); the segment's own length while that is unknown.
fn patience(played: Option<(i64, Instant)>, held: Held) -> Duration {
    let left = match played {
        Some((at, when)) if when.elapsed() < PLAYHEAD_FRESH => {
            let now = at.saturating_add(i64::try_from(when.elapsed().as_millis()).unwrap_or(i64::MAX));
            held.id.saturating_sub(now).saturating_sub(BUFFER_MS)
        }
        _ => i64::from(held.duration),
    };
    Duration::from_millis(u64::try_from(left.clamp(0, PATIENCE_MAX_MS)).unwrap_or(0))
}

/// A segment whole, with its type: a refusal, or a body past `pool::SEGMENT_MAX`, is an error.
async fn whole(http: &Http, session: &Session, fetch: &Fetch<'_>) -> Result<(Option<HeaderValue>, Bytes)> {
    let upstream = &fetch.upstream;
    let response = session.relay_one(http, fetch, None).await?;
    if response.status() != StatusCode::OK {
        return Err(IptvError::Network(format!("{upstream}: {}", response.status())));
    }
    let content_type = response.headers().get(CONTENT_TYPE).cloned();
    let body = Limited::new(response.into_body(), pool::SEGMENT_MAX).collect().await.map_err(|e| IptvError::Network(format!("{upstream}: {e}")))?;
    Ok((content_type, body.to_bytes()))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::super::tests::{DATED, addresses, bytes, get, open, open_shared, transport_stream};
    use super::*;
    use crate::{Relay, RelayServer, lock};

    /// The people watching together: each want counted, answered with `answer` into the pool of its token when there is
    /// one, past the first `late` wants.
    #[derive(Default)]
    struct Group {
        answer: Option<Vec<u8>>,
        late: usize,
        pools: Mutex<HashMap<String, Arc<Pool>>>,
        wants: Mutex<Vec<Held>>,
    }

    impl Repair for Group {
        fn want(&self, token: &str, held: Held) {
            let asked = {
                let mut wants = lock(&self.wants);
                wants.push(held);
                wants.len()
            };
            if let (true, Some(answer), Some(pool)) = (asked > self.late, &self.answer, lock(&self.pools).get(token)) {
                pool.keep(held, Bytes::from(answer.clone()));
            }
        }
    }

    /// A shared view of `DATED` whose second segment `b.ts` the mock answers, the group `group`.
    async fn open_repaired(server: &MockServer, group: Arc<Group>) -> (RelayServer, Arc<Pool>, String) {
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(server).await;
        let (relay, local) = open_shared(server, "/live/index.m3u8").await;
        relay.repair(Some(group.clone()));
        let (_, _, playlist) = get(local.as_str(), None).await;
        let pool = relay.pool(local.as_str()).unwrap();
        lock(&group.pools).insert(relay.token_of(local.as_str()).unwrap().to_owned(), pool.clone());
        (relay, pool, addresses(&playlist)[1].clone())
    }

    const B: Held = Held { id: 1_796_760_005_005, duration: 5_005 };

    #[tokio::test]
    async fn a_segment_its_server_fails_comes_back_from_the_group() {
        let server = MockServer::start().await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        let group = Arc::new(Group { answer: Some(transport_stream(90_000)), ..Group::default() });
        let (_relay, pool, segment) = open_repaired(&server, group.clone()).await;
        assert_eq!(bytes(&segment).await, (200, transport_stream(90_000)));
        assert_eq!(*lock(&group.wants), [B], "asked at once, the server having failed");
        assert_eq!(pool.chunk(B.id).as_deref(), Some(&transport_stream(90_000)[..]));
    }

    #[tokio::test]
    async fn a_segment_late_for_the_player_is_asked_of_the_group_and_the_first_answer_wins() {
        let server = MockServer::start().await;
        let slow = ResponseTemplate::new(200).set_body_raw(transport_stream(1), "video/mp2t").set_delay(Duration::from_secs(5));
        Mock::given(path("/live/b.ts")).respond_with(slow).mount(&server).await;
        let group = Arc::new(Group { answer: Some(transport_stream(90_000)), ..Group::default() });
        let (_relay, pool, segment) = open_repaired(&server, group.clone()).await;
        pool.playhead(B.id);
        let started = Instant::now();
        assert_eq!(bytes(&segment).await, (200, transport_stream(90_000)), "the group's");
        assert!(started.elapsed() < Duration::from_secs(4), "not waiting for the server");
        assert_eq!(lock(&group.wants).len(), 1);
    }

    #[tokio::test]
    async fn a_segment_nobody_in_the_group_kept_at_first_is_asked_of_it_again() {
        let server = MockServer::start().await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        let group = Arc::new(Group { answer: Some(transport_stream(90_000)), late: 1, ..Group::default() });
        let (_relay, _pool, segment) = open_repaired(&server, group.clone()).await;
        assert_eq!(bytes(&segment).await, (200, transport_stream(90_000)));
        assert_eq!(*lock(&group.wants), [B, B]);
    }

    #[tokio::test]
    async fn a_segment_nobody_in_the_group_has_is_fetched_again_from_its_server() {
        let server = MockServer::start().await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(503)).up_to_n_times(2).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(transport_stream(90_000), "video/mp2t")).mount(&server).await;
        let group = Arc::new(Group::default());
        let (_relay, pool, segment) = open_repaired(&server, group.clone()).await;
        assert_eq!(bytes(&segment).await, (200, transport_stream(90_000)));
        assert_eq!(*lock(&group.wants), [B]);
        assert_eq!(pool.chunks(), [B], "kept for the others");
    }

    #[tokio::test]
    async fn a_stream_not_shared_is_never_asked_of_the_group() {
        let server = MockServer::start().await;
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/live/b.ts")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        let (relay, local) = open(&server, "/live/index.m3u8", Relay::default()).await;
        let group = Arc::new(Group { answer: Some(transport_stream(90_000)), ..Group::default() });
        relay.repair(Some(group.clone()));
        let (_, _, playlist) = get(local.as_str(), None).await;
        assert_eq!(bytes(&addresses(&playlist)[1]).await.0, 500, "the server's answer, as it came");
        assert!(lock(&group.wants).is_empty());
    }

    #[test]
    fn the_group_is_asked_once_the_player_would_come_within_its_buffer() {
        let held = |id| Held { id, duration: 2_000 };
        assert_eq!(patience(None, held(10_000)), Duration::from_millis(2_000), "the segment's length, the player unknown");
        let now = Some((0, Instant::now()));
        let waited = patience(now, held(10_000));
        assert!(waited <= Duration::from_millis(8_000) && waited > Duration::from_millis(7_000), "{waited:?}");
        assert_eq!(patience(now, held(1_000)), Duration::ZERO, "already within the buffer");
        assert_eq!(patience(now, held(3_600_000)), Duration::from_millis(PATIENCE_MAX_MS as u64), "at most");
        assert_eq!(patience(Some((0, Instant::now() - PLAYHEAD_FRESH)), held(10_000)), Duration::from_millis(2_000), "a stale position");
    }
}
