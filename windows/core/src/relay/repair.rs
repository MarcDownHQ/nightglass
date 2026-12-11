//! While people watch together, a shared view's segment its server fails or sends too late is asked of the group too,
//! and the first whole answer is served.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Response, StatusCode};
use tokio::sync::Notify;

use super::{Body, Fetch, Held, Pool, Session, pool, status};
use crate::{Http, IptvError, Result};

/// A shared view's segment that failed is fetched again after this long, while the group is asked for it.
const REFETCH_AFTER: Duration = Duration::from_millis(500);
/// A shared view's segment that neither its server nor the group sent within this long is a failure for the player.
const REPAIR_FOR: Duration = Duration::from_secs(30);

/// The people watching together, as a relay asks them for a segment of a shared view it could not fetch in time.
pub trait Repair: Send + Sync + 'static {
    /// Asks for `held` of the stream `pool` keeps: whoever sends it back keeps it in `pool`.
    fn want(&self, pool: &Arc<Pool>, held: Held);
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
            () = tokio::time::sleep(pool.patience(held)) => {}
            () = failed.notified() => {}
        }
        repair.want(&pool, held);
        pool.wait(held.id).await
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
    use std::sync::Mutex;
    use std::time::Instant;

    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::super::tests::{DATED, addresses, bytes, get, open, open_shared, transport_stream};
    use super::*;
    use crate::{Relay, RelayServer, lock};

    /// The people watching together: each want counted, answered with `answer` into the pool when there is one.
    #[derive(Default)]
    struct Group {
        answer: Option<Vec<u8>>,
        wants: Mutex<Vec<Held>>,
    }

    impl Repair for Group {
        fn want(&self, pool: &Arc<Pool>, held: Held) {
            lock(&self.wants).push(held);
            if let Some(answer) = &self.answer {
                pool.keep(held, Bytes::from(answer.clone()));
            }
        }
    }

    /// A shared view of `DATED` whose second segment `b.ts` the mock answers, the group `group`.
    async fn open_repaired(server: &MockServer, group: Arc<Group>) -> (RelayServer, Arc<Pool>, String) {
        Mock::given(path("/live/index.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(DATED, "application/vnd.apple.mpegurl")).mount(server).await;
        let (relay, local) = open_shared(server, "/live/index.m3u8").await;
        relay.repair(Some(group));
        let (_, _, playlist) = get(local.as_str(), None).await;
        let pool = relay.pool(local.as_str()).unwrap();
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
}
