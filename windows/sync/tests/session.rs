use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use nightglass_sync::{
    Chunk, Coop, Flow, Framed, Grid, JoinError, LocalView, MAIN, Player, Pool, Reason, Relays, Session, Settings, Sink, State, StreamRef, read_chunk, settings, tile, tile_index, write_chunk,
};
use serde_json::{Value, json};
use wyrmyon_testkit::MailboxServer;

/// The broadcaster's clock where the fake streams start.
const ORIGIN: i64 = 1_765_000_000_000;

/// A live stream on a broadcaster's clock: the picture runs at its speed, a jump lands at once, and
/// the 30 s before the live edge are in the cache.
struct Fake(Mutex<FakeState>);

struct FakeState {
    absolute: f64,
    since: Instant,
    speed: f64,
    paused: bool,
    seeks: usize,
}

impl FakeState {
    fn now(&self) -> f64 {
        if self.paused { self.absolute } else { self.absolute + self.since.elapsed().as_secs_f64() * 1000.0 * self.speed }
    }

    fn rebase(&mut self) {
        self.absolute = self.now();
        self.since = Instant::now();
    }
}

impl Fake {
    fn at(offset: i64) -> Arc<Self> {
        Arc::new(Self(Mutex::new(FakeState { absolute: (ORIGIN + 60_000 + offset) as f64, since: Instant::now(), speed: 1.0, paused: false, seeks: 0 })))
    }

    fn absolute(&self) -> i64 {
        self.0.lock().unwrap().now() as i64
    }

    fn paused(&self) -> bool {
        self.0.lock().unwrap().paused
    }

    fn seeks(&self) -> usize {
        self.0.lock().unwrap().seeks
    }

    /// What the app's player would report now.
    fn events(&self) -> [Value; 4] {
        let (absolute, paused) = {
            let state = self.0.lock().unwrap();
            (state.now() as i64, state.paused)
        };
        let time = (absolute - ORIGIN) as f64 / 1000.0;
        [
            json!({ "event": "property", "name": "pause", "value": paused }),
            json!({ "event": "property", "name": "cache-start", "value": 0.0 }),
            json!({ "event": "property", "name": "demuxer-cache-time", "value": time + 30.0 }),
            json!({ "event": "property", "name": "time-pos", "value": time, "absolute": absolute }),
        ]
    }
}

impl Player for Fake {
    fn seek(&self, _: &str, absolute: i64) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.absolute = absolute as f64;
        state.seeks += 1;
    }

    fn speed(&self, _: &str, speed: f64) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.speed = speed;
    }

    fn pause(&self, _: &str, paused: bool) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.paused = paused;
    }
}

/// A multi-view's players, by tile index.
struct Tiles(Vec<Arc<Fake>>);

impl Tiles {
    fn of(&self, view: &str) -> &Fake {
        &self.0[tile_index(view).expect("a tile")]
    }
}

impl Player for Tiles {
    fn seek(&self, view: &str, absolute: i64) {
        self.of(view).seek(view, absolute);
    }

    fn speed(&self, view: &str, speed: f64) {
        self.of(view).speed(view, speed);
    }

    fn pause(&self, view: &str, paused: bool) {
        self.of(view).pause(view, paused);
    }
}

fn local(server: &MailboxServer) -> Settings {
    Settings { relay_url: server.url(), iroh_relays: Relays::Disabled, ..settings() }
}

/// Reports each main player to its session, as the app does with its `mpv` events.
fn report(pairs: Vec<(Arc<Session>, Arc<Fake>)>) {
    report_views(pairs.into_iter().map(|(session, fake)| (session, MAIN.to_owned(), fake)).collect());
}

fn report_views(players: Vec<(Arc<Session>, String, Arc<Fake>)>) {
    tokio::spawn(async move {
        loop {
            for (session, view, fake) in &players {
                for event in fake.events() {
                    session.event(view, &event);
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
}

async fn until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn stream(channel: &str, name: &str) -> Option<StreamRef> {
    Some(StreamRef { provider: "m3u".into(), channel: channel.into(), name: name.into(), epg: None })
}

fn channel() -> Option<StreamRef> {
    stream("tf1", "TF1")
}

/// What a follower is told the host's view with the sound plays.
fn shown_main(follower: &Session) -> Option<StreamRef> {
    let shown = follower.status().host?;
    shown.views.into_iter().find(|v| Some(&v.id) == shown.main.as_ref())?.stream
}

#[tokio::test(flavor = "multi_thread")]
async fn two_followers_keep_to_the_host_until_it_leaves() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), None, None, |_| {}));
    let code = host.status().code.expect("a code to share");
    host.stream(channel());
    let host_player = Fake::at(0);

    let behind = Fake::at(-5_000);
    let ahead = Fake::at(3_000);
    let first = Arc::new(Session::join(local(&server), &code, behind.clone(), nowhere(), None, |_| {}).await.unwrap());
    let second = Arc::new(Session::join(local(&server), &code.replace('-', " "), ahead.clone(), nowhere(), None, |_| {}).await.unwrap());
    for follower in [&first, &second] {
        follower.stream(channel());
    }
    report(vec![(host.clone(), host_player.clone()), (first.clone(), behind.clone()), (second.clone(), ahead.clone())]);
    until("both followers counted", || host.status().followers == 2).await;

    until("both followers on the host's picture", || {
        let on = |s: &Session, f: &Fake| s.status().state == State::Following && (f.absolute() - host_player.absolute()).abs() <= 100;
        on(&first, &behind) && on(&second, &ahead)
    })
    .await;
    assert_eq!(shown_main(&first), channel());
    assert!(behind.seeks() >= 1 && ahead.seeks() >= 1);

    host_player.pause(MAIN, true);
    until("the followers paused with the host", || behind.paused() && ahead.paused()).await;

    first.desync(true);
    until("the first follower desynced", || first.status().state == State::Desynced).await;
    host_player.pause(MAIN, false);
    until("the second follower playing again", || !ahead.paused()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(behind.paused(), "a desynced follower is not moved");

    first.desync(false);
    until("the first follower back with the host", || !behind.paused()).await;

    host.stop();
    until("the followers told the host left", || {
        [&first, &second].iter().all(|s| s.status().state == State::Ended && s.status().reason == Some(Reason::HostLeft))
    })
    .await;
    until("the host without followers", || host.status().followers == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follower_on_another_channel_waits() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), None, None, |_| {}));
    host.stream(channel());
    let host_player = Fake::at(0);
    let fake = Fake::at(-10_000);
    let follower = Arc::new(Session::join(local(&server), &host.status().code.unwrap(), fake.clone(), nowhere(), None, |_| {}).await.unwrap());
    follower.stream(stream("fr2", "France 2"));
    report(vec![(host.clone(), host_player), (follower.clone(), fake.clone())]);
    until("the host's channel known", || shown_main(&follower) == channel()).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(follower.status().state, State::Waiting);
    assert_eq!(fake.seeks(), 0);
    follower.stop();
    until("the follower gone", || host.status().followers == 0).await;
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_nobody_waits_on_gives_up() {
    let server = MailboxServer::start().await;
    let started = Instant::now();
    let joined = Session::join_within(local(&server), "1234567-guitar-revenge", Duration::from_millis(500), Fake::at(0), nowhere(), None, |_| {}).await;
    assert!(matches!(joined, Err(JoinError::NoHost)));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_guess_retires_the_code_and_a_new_one_lets_followers_in() {
    let server = MailboxServer::start().await;
    let host = Session::host(local(&server), None, None, |_| {});
    let code = host.status().code.unwrap();
    let nameplate = code.split('-').next().unwrap();
    let guess = Session::join(local(&server), &format!("{nameplate}-wrong-guess"), Fake::at(0), nowhere(), None, |_| {}).await;
    assert!(matches!(guess, Err(JoinError::WrongCode)));
    until("the code retired", || host.status().code.is_none()).await;
    assert_eq!(host.status().reason, Some(Reason::CodeGuessed));

    host.renew_code();
    until("a new code", || host.status().code.is_some()).await;
    let renewed = host.status().code.unwrap();
    assert_ne!(renewed, code);
    let follower = Session::join(local(&server), &renewed, Fake::at(0), nowhere(), None, |_| {}).await.unwrap();
    until("the follower counted", || host.status().followers == 1).await;
    follower.stop();
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_multi_view_follower_keeps_each_tile_to_the_host_s() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), None, None, |_| {}));
    let grid = Some(Grid { count: 2, arrangement: "equal".into() });
    let view = |i, stream| LocalView { id: tile(i), stream, follows: None, restream: false };
    let (tf1, fr2) = (channel(), stream("fr2", "France 2"));
    host.views(vec![view(1, fr2.clone()), view(0, tf1.clone())], Some(tile(0)), grid.clone());
    let host_tiles = [Fake::at(0), Fake::at(20_000)];

    let mine = Tiles(vec![Fake::at(-4_000), Fake::at(25_000)]);
    let (left, right) = (mine.0[0].clone(), mine.0[1].clone());
    let follower = Arc::new(Session::join(local(&server), &host.status().code.unwrap(), mine, nowhere(), None, |_| {}).await.unwrap());
    report_views(vec![
        (host.clone(), tile(0), host_tiles[0].clone()),
        (host.clone(), tile(1), host_tiles[1].clone()),
        (follower.clone(), tile(0), left.clone()),
        (follower.clone(), tile(1), right.clone()),
    ]);
    until("the host's grid known", || follower.status().host.is_some_and(|h| h.grid == grid)).await;
    let shown = follower.status().host.unwrap();
    assert_eq!(shown.views.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["tile1", "tile0"], "in the grid's order");
    assert_eq!(shown.main, Some(tile(0)));

    follower.views(vec![view(0, tf1.clone()), view(1, fr2.clone())], Some(tile(0)), grid.clone());
    until("both tiles on the host's pictures", || {
        follower.status().state == State::Following
            && (left.absolute() - host_tiles[0].absolute()).abs() <= 100
            && (right.absolute() - host_tiles[1].absolute()).abs() <= 100
    })
    .await;

    host_tiles[1].pause(MAIN, true);
    until("only the paused tile paused", || right.paused()).await;
    assert!(!left.paused());
    follower.stop();
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_single_player_follows_the_host_s_tile_with_the_sound() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), None, None, |_| {}));
    let view = |i, stream| LocalView { id: tile(i), stream, follows: None, restream: false };
    host.views(vec![view(0, stream("fr2", "France 2")), view(1, channel())], Some(tile(1)), Some(Grid { count: 2, arrangement: "equal".into() }));
    let host_tiles = [Fake::at(-30_000), Fake::at(0)];
    let fake = Fake::at(-6_000);
    let follower = Arc::new(Session::join(local(&server), &host.status().code.unwrap(), fake.clone(), nowhere(), None, |_| {}).await.unwrap());
    follower.views(vec![LocalView { id: MAIN.into(), stream: channel(), follows: Some(tile(1)), restream: false }], Some(MAIN.into()), None);
    report_views(vec![
        (host.clone(), tile(0), host_tiles[0].clone()),
        (host.clone(), tile(1), host_tiles[1].clone()),
        (follower.clone(), MAIN.into(), fake.clone()),
    ]);
    until("the main player on the host's tile", || {
        follower.status().state == State::Following && (fake.absolute() - host_tiles[1].absolute()).abs() <= 100
    })
    .await;
    follower.stop();
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_v1_peer_is_another_app() {
    let server = MailboxServer::start().await;
    let old = Settings { relay_url: server.url(), iroh_relays: Relays::Disabled, ..Settings::new(nightglass_sync::session::APPID, "nightglass-sync-v1") };
    let host = Session::host(old, None, None, |_| {});
    let joined = Session::join(local(&server), &host.status().code.unwrap(), Fake::at(0), nowhere(), None, |_| {}).await;
    assert!(matches!(joined, Err(JoinError::OtherApp)));
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn chunks_travel_on_streams_of_their_own_beside_the_messages() {
    let server = MailboxServer::start().await;
    let host = wyrmyon_link::Host::new(local(&server), 2);
    let code = host.code().clone();
    let settings = local(&server);
    let (accepted, joined) = tokio::join!(host.accept(), wyrmyon_link::join(&settings, code));
    let (sender, receiver) = (accepted.unwrap(), joined.unwrap());
    let body = vec![0x47; 300_000];
    let mut stream = sender.open_stream().await.unwrap();
    write_chunk(&mut stream, Flow::Restream, MAIN, 42, &body).await.unwrap();
    sender.send(b"after the chunk").await.unwrap();
    assert_eq!(receiver.receive().await.unwrap().as_deref(), Some(&b"after the chunk"[..]));
    let mut incoming = receiver.accept_stream().await.unwrap().expect("a stream");
    assert_eq!(read_chunk(&mut incoming).await.unwrap(), Framed { flow: Flow::Restream, view: MAIN.into(), id: 42, body: body.into() });
    sender.close().await;
    receiver.close().await;
}

/// A host's pool: chunks of 2 s on the broadcaster's clock, named from `ORIGIN`, for the views it keeps.
struct Kept {
    views: Vec<String>,
    count: usize,
}

impl Pool for Kept {
    fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
        self.views.iter().any(|v| v == view).then(|| (0..self.count).map(|i| Chunk { id: ORIGIN + i as i64 * 2_000, duration: 2_000 }).collect())
    }

    fn chunk(&self, view: &str, id: i64) -> Option<Bytes> {
        self.chunks(view)?.iter().any(|c| c.id == id).then(|| id.to_be_bytes().repeat(1_000).into())
    }
}

/// A follower's sink that keeps nothing.
fn nowhere() -> Arc<dyn Sink> {
    Arc::new(Got::default())
}

#[derive(Default)]
struct Got(Mutex<Vec<(String, Chunk, Bytes)>>);

impl Sink for Got {
    fn chunk(&self, view: &str, chunk: Chunk, body: Bytes) {
        self.0.lock().unwrap().push((view.to_owned(), chunk, body));
    }

    fn ended(&self, view: &str) {
        self.0.lock().unwrap().retain(|(v, ..)| v != view);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follower_without_the_channel_watches_it_through_the_host_in_sync() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), None, None, |_| {}));
    let views = vec![LocalView { id: tile(0), stream: channel(), follows: None, restream: false }, LocalView { id: tile(1), stream: stream("fr2", "France 2"), follows: None, restream: false }];
    host.views(views, Some(tile(0)), Some(Grid { count: 2, arrangement: "equal".into() }));
    host.share(Some(Arc::new(Kept { views: vec![tile(0)], count: 30 })));
    let host_player = Fake::at(0);

    let fake = Fake::at(-8_000);
    let got = Arc::new(Got::default());
    let follower = Arc::new(Session::join(local(&server), &host.status().code.unwrap(), fake.clone(), got.clone(), None, |_| {}).await.unwrap());
    follower.missing(vec![tile(0), tile(1)]);
    follower.views(vec![LocalView { id: tile(0), stream: None, follows: None, restream: true }], Some(tile(0)), None);
    report_views(vec![(host.clone(), tile(0), host_player.clone()), (follower.clone(), tile(0), fake.clone())]);

    until("tile 0 passed on, tile 1 not", || follower.status().restreamed == [tile(0)]).await;
    until("the chunks from 20 s behind the newest", || got.0.lock().unwrap().len() == 11).await;
    {
        let got = got.0.lock().unwrap();
        let first = &got.iter().min_by_key(|(_, c, _)| c.id).unwrap();
        assert_eq!((first.0.as_str(), first.1.id, first.1.duration), ("tile0", ORIGIN + 38_000, 2_000));
        assert_eq!(first.2, (ORIGIN + 38_000).to_be_bytes().repeat(1_000));
    }
    until("the host counts its upload", || host.status().uploads.iter().any(|u| u.follower == 1 && u.views == [tile(0)])).await;
    until("the follower in sync on the view passed on", || {
        follower.status().state == State::Following && (fake.absolute() - host_player.absolute()).abs() <= 100
    })
    .await;

    host.share(None);
    until("nothing passed on once the host stops sharing", || follower.status().restreamed.is_empty()).await;
    assert!(got.0.lock().unwrap().is_empty(), "the view's chunks are dropped");
    until("the host's upload gone", || host.status().uploads.is_empty()).await;
    follower.stop();
    host.stop();
}

/// Chunks of a fake stream, each 2 s on the broadcaster's clock from `ORIGIN`.
const CHUNKS: i64 = 20;

fn chunk_id(i: i64) -> i64 {
    ORIGIN + i * 2_000
}

/// Chunk `i` as a member playing `rendition` fetches it.
fn rendition_of(rendition: u8, i: i64) -> Bytes {
    [&[rendition; 8][..], &chunk_id(i).to_be_bytes()].concat().repeat(500).into()
}

/// What one member's relay keeps of the main view: the fake stream in its `rendition`, but the chunks it lost. A
/// `protected` one keeps nothing it could pass on, as a relay keeps nothing of a protected or decoded stream.
struct Fetched {
    rendition: u8,
    protected: bool,
    kept: Mutex<BTreeMap<i64, Bytes>>,
    /// Where its player said it was, each time.
    playheads: Mutex<Vec<i64>>,
}

impl Fetched {
    fn losing(rendition: u8, lost: &[i64]) -> Arc<Self> {
        let kept = (0..CHUNKS).filter(|i| !lost.contains(i)).map(|i| (chunk_id(i), rendition_of(rendition, i))).collect();
        Arc::new(Self { rendition, protected: false, kept: Mutex::new(kept), playheads: Mutex::default() })
    }

    fn protected(rendition: u8) -> Arc<Self> {
        Arc::new(Self { protected: true, ..Arc::into_inner(Self::losing(rendition, &[])).unwrap() })
    }

    /// The chunks it still lacks, by number.
    fn missing(&self) -> Vec<i64> {
        let kept = self.kept.lock().unwrap();
        (0..CHUNKS).filter(|i| !kept.contains_key(&chunk_id(*i))).collect()
    }

    /// Whether each chunk it keeps is of its own rendition.
    fn all_its_own(&self) -> bool {
        self.kept.lock().unwrap().iter().all(|(&id, body)| *body == rendition_of(self.rendition, (id - ORIGIN) / 2_000))
    }

    /// The relay asks for what it lacks, as it does for each segment that fails or comes too late.
    fn wants(self: &Arc<Self>, session: Arc<Session>) {
        let fetched = self.clone();
        tokio::spawn(async move {
            loop {
                for i in fetched.missing() {
                    session.want(MAIN, Chunk { id: chunk_id(i), duration: 2_000 });
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        });
    }
}

impl Pool for Fetched {
    fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
        (view == MAIN && !self.protected).then(|| self.kept.lock().unwrap().keys().map(|&id| Chunk { id, duration: 2_000 }).collect())
    }

    fn chunk(&self, view: &str, id: i64) -> Option<Bytes> {
        if view != MAIN || self.protected {
            return None;
        }
        self.kept.lock().unwrap().get(&id).cloned()
    }
}

impl Coop for Fetched {
    fn repaired(&self, view: &str, chunk: Chunk, body: Bytes) {
        if view == MAIN && !self.protected {
            self.kept.lock().unwrap().insert(chunk.id, body);
        }
    }

    fn playhead(&self, view: &str, at: i64) {
        if view == MAIN {
            self.playheads.lock().unwrap().push(at);
        }
    }

    fn print(&self, view: &str, id: i64) -> Option<u64> {
        let body = self.chunk(view, id)?;
        let mut hasher = DefaultHasher::new();
        body.hash(&mut hasher);
        Some(hasher.finish())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn members_that_lost_different_chunks_put_the_whole_stream_back_together() {
    let server = MailboxServer::start().await;
    let kept_by_host = Fetched::losing(0, &[3, 4, 16]);
    let kept_by_first = Fetched::losing(0, &[5, 10, 16]);
    let kept_by_second = Fetched::losing(0, &[3, 12, 16]);
    let other_rendition = Fetched::losing(1, &[7]);
    let kept_protected = Fetched::protected(0);
    let host = Arc::new(Session::host(local(&server), None, Some(kept_by_host.clone()), |_| {}));
    host.stream(channel());
    kept_by_host.wants(host.clone());
    let code = host.status().code.unwrap();
    let mut followers = Vec::new();
    for fetched in [&kept_by_first, &kept_by_second, &other_rendition, &kept_protected] {
        let follower = Arc::new(Session::join(local(&server), &code, Fake::at(0), nowhere(), Some(fetched.clone()), |_| {}).await.unwrap());
        follower.stream(channel());
        fetched.wants(follower.clone());
        followers.push(follower);
    }

    until("the same rendition repaired from one another", || [&kept_by_host, &kept_by_first, &kept_by_second].iter().all(|f| f.missing() == [16])).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(kept_by_host.missing(), [16], "only another rendition and a protected stream keep it");
    assert_eq!(other_rendition.missing(), [7], "never repaired from another rendition");
    for fetched in [&kept_by_host, &kept_by_first, &kept_by_second, &other_rendition] {
        assert!(fetched.all_its_own());
    }
    for follower in &followers {
        follower.stop();
    }
    host.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_s_relay_hears_where_its_player_is_with_nobody_following() {
    let server = MailboxServer::start().await;
    let fetched = Fetched::losing(0, &[]);
    let host = Arc::new(Session::host(local(&server), None, Some(fetched.clone()), |_| {}));
    host.stream(channel());
    let player = Fake::at(0);
    report(vec![(host.clone(), player.clone())]);
    until("a playhead", || !fetched.playheads.lock().unwrap().is_empty()).await;
    let heard = *fetched.playheads.lock().unwrap().last().unwrap();
    assert!((heard - player.absolute()).abs() < 2_000, "{heard} against {}", player.absolute());
    assert_eq!(host.status().followers, 0);
    host.stop();
}
