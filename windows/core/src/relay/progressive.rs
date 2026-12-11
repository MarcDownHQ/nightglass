//! A shared view played as one progressive MPEG-TS stream: cut into chunks as it passes, kept in its pool, and while
//! people watch together, carried on from the pool and the group once its server stops sending.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, StreamBody};
use hyper::body::Frame;
use hyper::header::CONTENT_LENGTH;
use hyper::{Response, StatusCode};
use tokio::task::AbortHandle;
use url::Url;

use super::mpegts::{Chunker, GRID_MS};
use super::{Body, Fetch, Held, Pool, Repair, Session, lock};
use crate::Http;

/// The stream is opened again this long after its server stopped sending.
const REOPEN_AFTER: Duration = Duration::from_millis(500);
/// A chunk neither the server nor the group sent within this long ends the stream for the player.
const REPAIR_FOR: Duration = Duration::from_secs(30);

/// One player's stream of a shared progressive view.
pub(super) struct Progressive {
    pub(super) http: Http,
    pub(super) session: Arc<Session>,
    pub(super) upstream: Url,
    pub(super) port: u16,
    pub(super) token: String,
    pub(super) pool: Arc<Pool>,
    /// While people watch together.
    pub(super) repair: Option<Arc<dyn Repair>>,
}

enum State {
    Upstream { body: Body, chunker: Box<Chunker> },
    /// From the pool, its chunks fetched again from the server meanwhile.
    Pooled { next: i64, reopened: Reopened },
}

/// The stream opened again in the background, until the player lets go.
struct Reopened(AbortHandle);

impl Drop for Reopened {
    fn drop(&mut self) {
        self.0.abort();
    }
}

type Step = Option<(Result<Frame<Bytes>, std::io::Error>, Option<State>)>;

impl Progressive {
    /// `response`, the server's answer, passed on as it comes, cut into chunks kept in the pool. A stream of a length
    /// announced ends where it does.
    pub(super) fn serve(mut self, response: Response<Body>) -> Response<Body> {
        let (parts, body) = response.into_parts();
        if parts.headers.contains_key(CONTENT_LENGTH) {
            self.repair = None;
        }
        let stream = Arc::new(self);
        let first = State::Upstream { body, chunker: Box::default() };
        let frames = futures_util::stream::unfold(Some(first), move |state| {
            let stream = stream.clone();
            async move { stream.step(state?).await }
        });
        Response::from_parts(parts, BodyExt::boxed_unsync(StreamBody::new(frames)))
    }

    async fn step(self: Arc<Self>, state: State) -> Step {
        match state {
            State::Upstream { mut body, mut chunker } => {
                let end = match body.frame().await {
                    Some(Ok(frame)) => {
                        if let Some(data) = frame.data_ref() {
                            self.cut(&mut chunker, data);
                        }
                        return Some((Ok(frame), Some(State::Upstream { body, chunker })));
                    }
                    end => end,
                };
                let (Some(_), Some(line)) = (&self.repair, chunker.line()) else { return end.map(|e| (e, None)) };
                log::info!("relay: {}: stopped, carried on from the group", self.upstream);
                let reopened = Reopened(tokio::spawn(self.clone().reopen()).abort_handle());
                self.pooled(line + GRID_MS, reopened).await
            }
            State::Pooled { next, reopened } => self.pooled(next, reopened).await,
        }
    }

    /// The first chunk from `next` on: kept already, sent by the group, or fetched again from the server.
    async fn pooled(&self, next: i64, reopened: Reopened) -> Step {
        let found = match self.pool.first_from(next) {
            Some(found) => found,
            None => {
                if let Some(repair) = &self.repair {
                    repair.want(&self.token, Held { id: next, duration: GRID_MS as u32 });
                }
                tokio::time::timeout(REPAIR_FOR, self.pool.wait_from(next)).await.ok()?
            }
        };
        let (held, body) = found;
        Some((Ok(Frame::data(body)), Some(State::Pooled { next: held.id + GRID_MS, reopened })))
    }

    fn cut(&self, chunker: &mut Chunker, data: &[u8]) {
        *lock(&self.session.used) = Instant::now();
        for (held, body) in chunker.push(data, now_ms()) {
            self.pool.keep(held, body);
        }
        if let Some(offset) = chunker.offset() {
            let _ = lock(&self.session.clock).0.set(offset);
        }
    }

    async fn reopen(self: Arc<Self>) {
        loop {
            tokio::time::sleep(REOPEN_AFTER).await;
            let fetch = Fetch { upstream: self.upstream.clone(), port: self.port, token: &self.token, date: None };
            let response = match self.session.relay_one(&self.http, &fetch, None).await {
                Ok(response) if response.status() == StatusCode::OK => response,
                Ok(response) => {
                    log::info!("relay: {}: {}", self.upstream, response.status());
                    continue;
                }
                Err(e) => {
                    log::info!("relay: {e}");
                    continue;
                }
            };
            let mut chunker = Chunker::default();
            let mut body = response.into_body();
            while let Some(Ok(frame)) = body.frame().await {
                if let Some(data) = frame.data_ref() {
                    self.cut(&mut chunker, data);
                }
            }
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
