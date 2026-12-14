//! A shared view played as one progressive MPEG-TS stream: cut into chunks as it passes, kept in its pool, and while
//! people watch together, carried on from the pool and the group once its server stops sending.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, StreamBody};
use hyper::body::Frame;
use hyper::header::{CONTENT_LENGTH, CONTENT_TYPE};
use hyper::{Response, StatusCode};
use tokio::task::AbortHandle;
use url::Url;

use super::mpegts::{Chunker, GRID_MS, PACKET};
use super::{Body, Fetch, Held, Pool, Repair, Session, is_playlist, lock};
use crate::Http;

/// The stream is opened again this long after its server stopped sending, twice as long after each try that brought
/// nothing, up to `REOPEN_MAX`.
const REOPEN_AFTER: Duration = Duration::from_millis(500);
const REOPEN_MAX: Duration = Duration::from_secs(8);
/// A chunk missing is waited for this long before the stream skips to one kept past it.
const WANT_FOR: Duration = Duration::from_millis(GRID_MS as u64);
/// A chunk neither the server nor the group sent within this long ends the stream for the player.
const REPAIR_FOR: Duration = Duration::from_secs(30);

/// One player's stream of a shared progressive view.
pub(super) struct Progressive {
    http: Http,
    session: Arc<Session>,
    upstream: Url,
    port: u16,
    token: String,
    pool: Arc<Pool>,
    /// While people watch together.
    repair: Option<Arc<dyn Repair>>,
    /// Whether shared views keep their segments: while off, the stream keeps nothing and does not carry on.
    keeping: Arc<AtomicBool>,
}

enum State {
    /// `carry_on` when the stream is live and people watch together: once its server stops, the pool takes over.
    Upstream { body: Body, chunker: Box<Chunker>, carry_on: bool },
    /// From the pool, its chunks fetched again from the server meanwhile: chunk `next` from byte `from`, or whole after
    /// the `torn` bytes of a packet the player has.
    Pooled { next: i64, from: usize, torn: usize, reopened: Reopened },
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
    pub(super) fn new(http: &Http, session: &Arc<Session>, fetch: &Fetch, pool: Arc<Pool>, repair: Option<Arc<dyn Repair>>, keeping: &Arc<AtomicBool>) -> Self {
        Progressive {
            http: http.clone(),
            session: session.clone(),
            upstream: fetch.upstream.clone(),
            port: fetch.port,
            token: fetch.token.to_owned(),
            pool,
            repair,
            keeping: keeping.clone(),
        }
    }

    fn keeping(&self) -> bool {
        self.keeping.load(Ordering::SeqCst)
    }

    /// Whether `response` is a progressive stream: a body that is not a playlist.
    fn accepts(&self, response: &Response<Body>) -> bool {
        matches!(response.status(), StatusCode::OK | StatusCode::PARTIAL_CONTENT) && !is_playlist(&self.upstream, response.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()))
    }

    /// `response`, the server's answer, passed on as it comes, cut into chunks kept in the pool; as it is when it is not
    /// a progressive stream. A stream of a length announced ends where it does.
    pub(super) fn serve(self, response: Response<Body>) -> Response<Body> {
        if !self.accepts(&response) {
            return response;
        }
        let (parts, body) = response.into_parts();
        let carry_on = self.repair.is_some() && !parts.headers.contains_key(CONTENT_LENGTH);
        let stream = Arc::new(self);
        let first = State::Upstream { body, chunker: Box::default(), carry_on };
        let frames = futures_util::stream::unfold(Some(first), move |state| {
            let stream = stream.clone();
            async move { stream.step(state?).await }
        });
        Response::from_parts(parts, BodyExt::boxed_unsync(StreamBody::new(frames)))
    }

    async fn step(self: Arc<Self>, state: State) -> Step {
        match state {
            State::Upstream { mut body, mut chunker, carry_on } => {
                let end = match body.frame().await {
                    Some(Ok(frame)) => {
                        if let Some(data) = frame.data_ref() {
                            self.cut(&mut chunker, data);
                        }
                        return Some((Ok(frame), Some(State::Upstream { body, chunker, carry_on })));
                    }
                    end => end,
                };
                let (true, Some(within)) = (carry_on && self.keeping(), chunker.within()) else { return end.map(|e| (e, None)) };
                log::info!("relay: {}: stopped, carried on from the group", self.upstream);
                let reopened = Reopened(tokio::spawn(self.clone().reopen()).abort_handle());
                let (next, from) = within.at.map_or((within.line + GRID_MS, 0), |at| (within.line, at));
                self.pooled(next, from, within.torn, reopened).await
            }
            State::Pooled { next, from, torn, reopened } => self.pooled(next, from, torn, reopened).await,
        }
    }

    /// Chunk `next` on from byte `from`, or the first chunk past it whole after `torn` bytes that make up a packet.
    async fn pooled(&self, next: i64, from: usize, torn: usize, reopened: Reopened) -> Step {
        *lock(&self.session.used) = Instant::now();
        let (id, body) = self.take(next).await?;
        let data = if id == next && from > 0 {
            body.slice(from.min(body.len())..)
        } else if torn > 0 {
            [&vec![0xff; PACKET - torn][..], &body].concat().into()
        } else {
            body
        };
        Some((Ok(Frame::data(data)), Some(State::Pooled { next: id + GRID_MS, from: 0, torn: 0, reopened })))
    }

    /// Chunk `next`: kept already, or asked of the group while the server is opened again. Past `WANT_FOR` without it,
    /// the first chunk kept past it; past `REPAIR_FOR` with nothing, or once the sync session ends, the end.
    async fn take(&self, next: i64) -> Option<(i64, Bytes)> {
        if !self.keeping() {
            return None;
        }
        if let Some(body) = self.pool.chunk(next) {
            return Some((next, body));
        }
        if let Some(repair) = &self.repair {
            repair.want(&self.token, Held { id: next, duration: GRID_MS as u32 });
        }
        let since = Instant::now();
        loop {
            if let Ok(body) = tokio::time::timeout(WANT_FOR, self.pool.wait(next)).await {
                return Some((next, body));
            }
            if let Some((held, body)) = self.pool.first_from(next) {
                return Some((held.id, body));
            }
            if since.elapsed() >= REPAIR_FOR || !self.keeping() {
                return None;
            }
        }
    }

    fn cut(&self, chunker: &mut Chunker, data: &[u8]) {
        *lock(&self.session.used) = Instant::now();
        let chunks = chunker.push(data, now_ms());
        if !self.keeping() {
            return;
        }
        for (held, body) in chunks {
            self.pool.keep(held, body);
        }
        if let Some(offset) = chunker.offset() {
            let _ = lock(&self.session.clock).0.set(offset);
        }
    }

    async fn reopen(self: Arc<Self>) {
        let mut after = REOPEN_AFTER;
        loop {
            tokio::time::sleep(after).await;
            let fetch = Fetch { upstream: self.upstream.clone(), port: self.port, token: &self.token, date: None };
            let brought = match self.session.relay_one(&self.http, &fetch, None).await {
                Ok(response) if self.accepts(&response) => self.pump(response.into_body()).await,
                Ok(response) => {
                    log::info!("relay: {}: {}", self.upstream, response.status());
                    false
                }
                Err(e) => {
                    log::info!("relay: {e}");
                    false
                }
            };
            after = if brought { REOPEN_AFTER } else { (after * 2).min(REOPEN_MAX) };
        }
    }

    /// `body` cut into the pool as it comes, from where it starts: whether it brought anything.
    async fn pump(&self, mut body: Body) -> bool {
        let mut chunker = Chunker::default();
        let mut brought = false;
        while let Some(Ok(frame)) = body.frame().await {
            if let Some(data) = frame.data_ref() {
                brought |= !data.is_empty();
                self.cut(&mut chunker, data);
            }
        }
        brought
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::super::test_support::stream;
    use super::super::tests::{bytes, open, open_shared, provider};
    use super::*;
    use crate::{Config, Playback, Relay, RelayServer, Sharing};

    const PTS: i64 = 1_000_000;

    /// The chunks of `ts` as a relay cuts them now.
    fn chunks_of(ts: &[u8]) -> Vec<(Held, Bytes)> {
        Chunker::default().push(ts, now_ms())
    }

    fn first_pts_seconds(body: &[u8]) -> f64 {
        super::super::first_pts(body).unwrap() as f64 / 1e6
    }

    #[tokio::test]
    async fn a_shared_progressive_stream_passes_as_is_and_keeps_its_chunks_on_the_clock() {
        let server = MockServer::start().await;
        let ts = stream(PTS, 9);
        Mock::given(path("/live.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(ts.clone(), "video/mp2t")).mount(&server).await;
        let (relay, local) = open_shared(&server, "/live.ts").await;
        let clock = relay.new_load(local.as_str()).expect("a clock");
        assert_eq!(bytes(local.as_str()).await, (200, ts.clone()), "the stream as it came");
        let pool = relay.pool(local.as_str()).unwrap();
        let expected = chunks_of(&ts);
        assert!(expected.len() >= 3);
        assert_eq!(pool.chunks(), expected.iter().map(|(held, _)| *held).collect::<Vec<_>>());
        assert!(expected.iter().all(|(held, body)| pool.chunk(held.id).as_ref() == Some(body)), "the same bytes as any member's");
        let (held, body) = &expected[0];
        let shown = clock.wall_ms(first_pts_seconds(body)).expect("the clock set");
        assert!(shown >= held.id && shown < held.id + 40, "{shown} for {}", held.id);
    }

    #[tokio::test]
    async fn its_chunks_passed_on_play_on_the_same_clock() {
        let chunks = chunks_of(&stream(PTS, 9));
        let relay = RelayServer::new(Http::new());
        let restream = relay.restream();
        let url = restream.url().await.unwrap();
        for (held, body) in &chunks {
            restream.push(*held, body.clone());
        }
        let clock = relay.new_load(url.as_str()).unwrap();
        let (held, body) = &chunks[1];
        let (status, _) = bytes(url.join(&format!("{}.ts", held.id)).unwrap().as_str()).await;
        assert_eq!(status, 200);
        let shown = clock.wall_ms(first_pts_seconds(body)).unwrap();
        assert!((shown - held.id).abs() <= 1, "its first picture at its line, within a picture of the host: {shown} for {}", held.id);
    }

    #[tokio::test]
    async fn a_progressive_stream_not_shared_or_read_from_the_middle_keeps_nothing() {
        let server = MockServer::start().await;
        Mock::given(path("/live.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(stream(PTS, 5), "video/mp2t")).mount(&server).await;
        let (relay, local) = open(&server, "/live.ts", Relay::default()).await;
        assert_eq!(bytes(local.as_str()).await.0, 200);
        assert!(relay.pool(local.as_str()).is_none());
        let (relay, local) = open_shared(&server, "/live.ts").await;
        let ranged = reqwest::Client::new().get(local.as_str()).header("Range", "bytes=1000-").send().await.unwrap();
        ranged.bytes().await.unwrap();
        assert!(relay.pool(local.as_str()).unwrap().chunks().is_empty());
    }

    /// The people watching together: each want counted, answered into `pool` when `answers` has it.
    struct Group {
        answers: Vec<(Held, Bytes)>,
        pool: Mutex<Option<Arc<Pool>>>,
        wants: Mutex<Vec<Held>>,
    }

    impl Repair for Group {
        fn want(&self, _token: &str, held: Held) {
            lock(&self.wants).push(held);
            let answer = self.answers.iter().find(|(has, _)| has.id == held.id);
            if let (Some(pool), Some((has, body))) = (lock(&self.pool).as_ref(), answer) {
                pool.keep(*has, body.clone());
            }
        }
    }

    fn group(relay: &RelayServer, local: &Url, answers: Vec<(Held, Bytes)>) -> Arc<Group> {
        let group = Arc::new(Group { answers, pool: Mutex::new(relay.pool(local.as_str())), wants: Mutex::default() });
        relay.repair(Some(group.clone()));
        group
    }

    /// A live server that sends what `sends` holds with no length announced, then stops, on every connection.
    struct Live {
        url: Url,
        sends: Arc<Mutex<Vec<u8>>>,
        connections: Arc<AtomicUsize>,
    }

    fn live_server(ts: Vec<u8>) -> Live {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sends, connections) = (Arc::new(Mutex::new(ts)), Arc::new(AtomicUsize::new(0)));
        let (sent, counted) = (sends.clone(), connections.clone());
        std::thread::spawn(move || {
            for mut connection in listener.incoming().flatten() {
                counted.fetch_add(1, Ordering::SeqCst);
                let mut request = Vec::new();
                let mut buf = [0; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    match connection.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let _ = connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nConnection: close\r\n\r\n");
                let ts = lock(&sent).clone();
                let _ = connection.write_all(&ts);
            }
        });
        Live { url: Url::parse(&format!("http://{address}/live.ts")).unwrap(), sends, connections }
    }

    async fn shared(relay: &RelayServer, url: Url) -> Url {
        relay.keep_pools(true);
        let playback = Playback { relay: Some(Relay::default()), ..url.into() };
        relay.relay(provider(), Config::new(), playback, Sharing::Allowed).await.unwrap().url
    }

    /// Where chunk `body`'s first packet past its tables is in `ts`.
    fn found_in(ts: &[u8], body: &[u8]) -> usize {
        ts.windows(PACKET).position(|packet| packet == &body[2 * PACKET..3 * PACKET]).expect("in the stream")
    }

    #[tokio::test]
    async fn a_live_stream_its_server_stops_carries_on_from_the_group_where_it_stopped() {
        let whole = stream(PTS, 9);
        let chunks = chunks_of(&whole);
        let (line, cut) = (chunks[1].0.id, found_in(&whole, &chunks[1].1));
        let sent = cut + 5_000 + 57;
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, live_server(whole[..sent].to_vec()).url).await;
        let group = group(&relay, &local, chunks.clone());
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        let rest = &chunks[1].1[2 * PACKET + sent - cut..];
        let mut got = Vec::new();
        while got.len() < sent + rest.len() + chunks[2].1.len() {
            got.extend_from_slice(&response.chunk().await.unwrap().expect("carried on"));
        }
        drop(response);
        assert_eq!(got[..sent], whole[..sent], "the server's, then");
        assert_eq!(got[sent..sent + rest.len()], rest[..], "the rest of the chunk it stopped in, from the very byte");
        assert_eq!(got[sent + rest.len()..], chunks[2].1[..], "then the next");
        let wants: Vec<i64> = lock(&group.wants).iter().map(|held| held.id).collect();
        assert_eq!(wants[..2], [line, line + GRID_MS], "each chunk from the one the server stopped in");
    }

    #[tokio::test]
    async fn a_stream_whose_sync_session_ended_keeps_nothing_and_ends_with_its_server() {
        let whole = stream(PTS, 9);
        let chunks = chunks_of(&whole);
        let sent = found_in(&whole, &chunks[1].1) + 5_000 + 57;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let head = whole[..sent].to_vec();
        std::thread::spawn(move || {
            let Ok((mut connection, _)) = listener.accept() else { return };
            let _ = connection.read(&mut [0; 1024]);
            let _ = connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nConnection: close\r\n\r\n");
            let _ = connection.write_all(&head);
            let _ = stopped.recv();
        });
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, Url::parse(&format!("http://{address}/live.ts")).unwrap()).await;
        let group = group(&relay, &local, chunks.clone());
        let pool = relay.pool(local.as_str()).unwrap();
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        let got = read(&mut response, sent).await;
        assert_eq!(got[..], whole[..sent]);
        relay.keep_pools(false);
        stop.send(()).unwrap();
        let rest = tokio::time::timeout(Duration::from_secs(5), response.bytes()).await.expect("not carried on").unwrap();
        assert!(rest.is_empty(), "the server's, then the end");
        assert!(pool.chunks().is_empty(), "nothing kept once the session ended");
        assert!(lock(&group.wants).is_empty(), "the group not asked");
    }

    #[tokio::test]
    async fn a_stream_started_before_its_sync_session_keeps_its_chunks_once_it_starts() {
        let whole = stream(PTS, 9);
        let chunks = chunks_of(&whole);
        let sent = found_in(&whole, &chunks[2].1) + 5_000 + 57;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (go, went) = std::sync::mpsc::channel::<()>();
        let (head, tail) = (whole[..sent].to_vec(), whole[sent..].to_vec());
        std::thread::spawn(move || {
            let Ok((mut connection, _)) = listener.accept() else { return };
            let _ = connection.read(&mut [0; 1024]);
            let _ = connection.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nConnection: close\r\n\r\n");
            let _ = connection.write_all(&head);
            let _ = went.recv();
            let _ = connection.write_all(&tail);
        });
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, Url::parse(&format!("http://{address}/live.ts")).unwrap()).await;
        relay.keep_pools(false);
        let clock = relay.new_load(local.as_str()).expect("a clock");
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        let mut got = read(&mut response, sent).await;
        let Some(super::super::Served::Relayed(session)) = relay.served(relay.token_of(local.as_str()).unwrap()) else { panic!("not served") };
        let pool = session.pooling.as_ref().unwrap().pool.clone();
        assert!(pool.chunks().is_empty(), "nothing kept outside a session");
        assert_eq!(clock.wall_ms(first_pts_seconds(&chunks[0].1)), None, "no clock outside a session");
        relay.keep_pools(true);
        go.send(()).unwrap();
        got.extend_from_slice(&tokio::time::timeout(Duration::from_secs(5), response.bytes()).await.expect("ended").unwrap());
        assert_eq!(got, whole, "the stream as it came");
        let kept = pool.chunks();
        assert!(!kept.is_empty(), "kept once the session started");
        assert!(kept.iter().all(|held| held.id > chunks[1].0.id), "none cut before it started: {kept:?}");
        assert!(kept.iter().all(|held| chunks.iter().any(|(has, body)| has == held && pool.chunk(held.id).as_ref() == Some(body))), "the same chunks as any member's");
        assert!(clock.wall_ms(first_pts_seconds(&chunks[0].1)).is_some(), "the clock set once the session started");
    }

    #[tokio::test]
    async fn a_stream_carried_on_from_the_pool_is_in_use() {
        let whole = stream(PTS, 11);
        let chunks = chunks_of(&whole);
        let cut = found_in(&whole, &chunks[1].1);
        let sent = cut + 5_000 + 57;
        let live = live_server(whole[..sent].to_vec());
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, live.url.clone()).await;
        group(&relay, &local, chunks[..3].to_vec());
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        let rest = chunks[1].1.len() - (2 * PACKET + sent - cut);
        read(&mut response, sent + rest + chunks[2].1.len()).await;
        lock(&live.sends).clear();
        let Some(super::super::Served::Relayed(session)) = relay.served(relay.token_of(local.as_str()).unwrap()) else { panic!("not served") };
        *lock(&session.used) = Instant::now() - super::super::POOL_IDLE;
        let (held, body) = &chunks[3];
        relay.pool(local.as_str()).unwrap().keep(*held, body.clone());
        read(&mut response, body.len()).await;
        let used = async {
            while lock(&session.used).elapsed() >= super::super::POOL_IDLE {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), used).await.expect("not swept while played");
    }

    /// The bytes `response` sends, until there are at least `length`.
    async fn read(response: &mut reqwest::Response, length: usize) -> Vec<u8> {
        let mut got = Vec::new();
        while got.len() < length {
            got.extend_from_slice(&response.chunk().await.unwrap().expect("carried on"));
        }
        got
    }

    #[tokio::test]
    async fn a_chunk_missing_is_asked_for_rather_than_skipped_for_one_kept_past_it() {
        let whole = stream(PTS, 11);
        let chunks = chunks_of(&whole);
        let sent = found_in(&whole, &chunks[1].1) + 5_000 + 57;
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, live_server(whole[..sent].to_vec()).url).await;
        let group = group(&relay, &local, chunks.clone());
        let (later, body) = &chunks[3];
        relay.pool(local.as_str()).unwrap().keep(*later, body.clone());
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        let rest = chunks[1].1.len() - (2 * PACKET + sent - found_in(&whole, &chunks[1].1));
        let got = read(&mut response, sent + rest + chunks[2].1.len() + chunks[3].1.len()).await;
        drop(response);
        let next = &got[sent + rest..];
        assert_eq!(next[..chunks[2].1.len()], chunks[2].1[..], "the chunk missing, from the group");
        assert_eq!(next[chunks[2].1.len()..], chunks[3].1[..], "then the one kept");
        assert!(lock(&group.wants).iter().any(|held| held.id == chunks[2].0.id));
    }

    #[tokio::test]
    async fn a_server_back_refills_the_pool_and_is_let_go_with_the_player() {
        let whole = stream(PTS, 16);
        let chunks = chunks_of(&whole);
        let sent = found_in(&whole, &chunks[1].1) + 5_000 + 57;
        let back = found_in(&whole, &chunks[2].1) + 100;
        let relay = RelayServer::new(Http::new());
        let live = live_server(whole[..sent].to_vec());
        let local = shared(&relay, live.url.clone()).await;
        group(&relay, &local, Vec::new());
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        *lock(&live.sends) = whole[back..].to_vec();
        let pad = PACKET - sent % PACKET;
        let (_, first_back) = &chunks[3];
        let got = read(&mut response, sent + pad + first_back.len()).await;
        drop(response);
        assert!(got[sent..sent + pad].iter().all(|&b| b == 0xff), "the torn packet made whole");
        assert_eq!(got[sent + pad..sent + pad + first_back.len()], first_back[..], "then the first chunk the server sent back");
        let pool = relay.pool(local.as_str()).unwrap();
        assert!(chunks[3..].iter().all(|(held, body)| pool.chunk(held.id).as_ref() == Some(body)), "the pool refilled");
        tokio::time::sleep(REOPEN_AFTER).await;
        let opened = live.connections.load(Ordering::SeqCst);
        tokio::time::sleep(REOPEN_AFTER * 3).await;
        assert_eq!(live.connections.load(Ordering::SeqCst), opened, "not opened again once the player let go");
    }

    #[tokio::test]
    async fn a_server_that_brings_nothing_is_opened_again_less_and_less_often() {
        let whole = stream(PTS, 9);
        let chunks = chunks_of(&whole);
        let sent = found_in(&whole, &chunks[1].1) + 5_000 + 57;
        let live = live_server(whole[..sent].to_vec());
        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, live.url.clone()).await;
        group(&relay, &local, Vec::new());
        let mut response = reqwest::get(local.as_str()).await.unwrap();
        read(&mut response, sent).await;
        lock(&live.sends).clear();
        tokio::time::sleep(Duration::from_millis(4_000)).await;
        let opened = live.connections.load(Ordering::SeqCst);
        drop(response);
        assert!((2..=4).contains(&opened), "opened again after 0.5, 1.5 and 3.5 s, not every 0.5 s: {opened}");
    }

    #[tokio::test]
    async fn a_stream_of_a_known_length_or_watched_alone_ends_where_it_does() {
        let server = MockServer::start().await;
        let ts = stream(PTS, 5);
        Mock::given(path("/live.ts")).respond_with(ResponseTemplate::new(200).set_body_raw(ts.clone(), "video/mp2t")).mount(&server).await;
        let (relay, local) = open_shared(&server, "/live.ts").await;
        let group = group(&relay, &local, Vec::new());
        assert_eq!(bytes(local.as_str()).await, (200, ts.clone()), "its length announced");
        assert!(lock(&group.wants).is_empty());

        let relay = RelayServer::new(Http::new());
        let local = shared(&relay, live_server(ts.clone()).url).await;
        assert_eq!(bytes(local.as_str()).await, (200, ts), "nobody to carry on from");
    }
}
