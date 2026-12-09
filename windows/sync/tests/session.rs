use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nightglass_sync::{JoinError, Player, Reason, Relays, Session, Settings, State, StreamRef, settings};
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
    fn seek(&self, absolute: i64) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.absolute = absolute as f64;
        state.seeks += 1;
    }

    fn speed(&self, speed: f64) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.speed = speed;
    }

    fn pause(&self, paused: bool) {
        let mut state = self.0.lock().unwrap();
        state.rebase();
        state.paused = paused;
    }
}

fn local(server: &MailboxServer) -> Settings {
    Settings { relay_url: server.url(), iroh_relays: Relays::Disabled, ..settings() }
}

/// Reports each player to its session, as the app does with its `mpv` events.
fn report(pairs: Vec<(Arc<Session>, Arc<Fake>)>) {
    tokio::spawn(async move {
        loop {
            for (session, fake) in &pairs {
                for event in fake.events() {
                    session.event(&event);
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

#[tokio::test(flavor = "multi_thread")]
async fn two_followers_keep_to_the_host_until_it_leaves() {
    let server = MailboxServer::start().await;
    let host = Arc::new(Session::host(local(&server), |_| {}));
    let code = host.status().code.expect("a code to share");
    host.stream(channel());
    let host_player = Fake::at(0);

    let behind = Fake::at(-5_000);
    let ahead = Fake::at(3_000);
    let first = Arc::new(Session::join(local(&server), &code, behind.clone(), |_| {}).await.unwrap());
    let second = Arc::new(Session::join(local(&server), &code.replace('-', " "), ahead.clone(), |_| {}).await.unwrap());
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
    assert_eq!(first.status().stream, channel());
    assert!(behind.seeks() >= 1 && ahead.seeks() >= 1);

    host_player.pause(true);
    until("the followers paused with the host", || behind.paused() && ahead.paused()).await;

    first.desync(true);
    until("the first follower desynced", || first.status().state == State::Desynced).await;
    host_player.pause(false);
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
    let host = Arc::new(Session::host(local(&server), |_| {}));
    host.stream(channel());
    let host_player = Fake::at(0);
    let fake = Fake::at(-10_000);
    let follower = Arc::new(Session::join(local(&server), &host.status().code.unwrap(), fake.clone(), |_| {}).await.unwrap());
    follower.stream(stream("fr2", "France 2"));
    report(vec![(host.clone(), host_player), (follower.clone(), fake.clone())]);
    until("the host's channel known", || follower.status().stream == channel()).await;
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
    let joined = Session::join_within(local(&server), "1234567-guitar-revenge", Duration::from_millis(500), Fake::at(0), |_| {}).await;
    assert!(matches!(joined, Err(JoinError::NoHost)));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_guess_retires_the_code_and_a_new_one_lets_followers_in() {
    let server = MailboxServer::start().await;
    let host = Session::host(local(&server), |_| {});
    let code = host.status().code.unwrap();
    let nameplate = code.split('-').next().unwrap();
    let guess = Session::join(local(&server), &format!("{nameplate}-wrong-guess"), Fake::at(0), |_| {}).await;
    assert!(matches!(guess, Err(JoinError::WrongCode)));
    until("the code retired", || host.status().code.is_none()).await;
    assert_eq!(host.status().reason, Some(Reason::CodeGuessed));

    host.renew_code();
    until("a new code", || host.status().code.is_some()).await;
    let renewed = host.status().code.unwrap();
    assert_ne!(renewed, code);
    let follower = Session::join(local(&server), &renewed, Fake::at(0), |_| {}).await.unwrap();
    until("the follower counted", || host.status().followers == 1).await;
    follower.stop();
    host.stop();
}
