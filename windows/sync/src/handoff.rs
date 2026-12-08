//! Handoff between one's own devices. Two devices pair once with a short code and keep a shared
//! secret; from then on, a device that plays something listens on a private code derived from that
//! secret, and a device that starts asks each paired device what it plays, to carry on with it.
//!
//! What is played travels as a snapshot the page builds (a reference to the channel, film or episode
//! in the sources, with a position): never a stream address, which may hold a password or point at a
//! relay on the other device.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};
use wyrmyon_link::{Channel, Code, Error, Host, Settings};

use crate::session::{APPID, parse_code};

/// The offer of a pairing channel: a different app on the mailbox from sync's, so neither side
/// ever reads the other's messages.
pub const PAIR_APP: &str = "nightglass-pair-v1";
/// The offer of a handoff channel between paired devices.
pub const HANDOFF_APP: &str = "nightglass-handoff-v1";
const PAIR_WORDS: usize = 2;
/// A derived code changes every UTC day; a listener near midnight also listens on the next or the
/// previous day's, for a peer whose clock is a little ahead or behind.
const DAY_MS: i64 = 86_400_000;
const SKEW_MS: i64 = 10 * 60_000;
/// The peer on the other end of a handoff channel sends something at least this often: the iroh
/// connection drops after 30 s of silence.
const KEEPALIVE: Duration = Duration::from_secs(10);
const SILENCE: Duration = Duration::from_secs(25);
const LISTEN_AGAIN: Duration = Duration::from_secs(5);
/// A wrong key on a derived code: a stranger on the same nameplate, or a peer that forgot this one.
const LISTEN_AFTER_WRONG_KEY: Duration = Duration::from_secs(60);

#[must_use]
pub fn pair_settings() -> Settings {
    Settings::new(APPID, PAIR_APP)
}

#[must_use]
pub fn handoff_settings() -> Settings {
    Settings::new(APPID, HANDOFF_APP)
}

/// This device, as its paired devices know it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

impl Device {
    #[must_use]
    pub fn new(name: String) -> Self {
        Self { id: random_hex(16), name }
    }
}

/// A device paired with this one, and the secret both keep.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
    /// 32 random bytes in hex, made by the device that showed the pairing code.
    pub secret: String,
}

impl std::fmt::Debug for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Peer").field("id", &self.id).field("name", &self.name).finish_non_exhaustive()
    }
}

impl Peer {
    #[must_use]
    pub fn device(&self) -> Device {
        Device { id: self.id.clone(), name: self.name.clone() }
    }
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("the system's random source");
    hex::encode(buf)
}

/// The code `listener` listens on for the peer that shares `secret`, on `day` (days since the epoch, UTC).
/// A nameplate of 7 digits, which the mailbox never hands out, and 128 bits of password: only the two
/// devices can open it, and a stranger who lands on the same nameplate fails the key exchange.
#[must_use]
pub fn derived_code(secret: &str, listener: &str, day: i64) -> Code {
    let key = blake3::derive_key("github.com/MarcDownHQ/nightglass handoff-v1 code", secret.as_bytes());
    let hash = blake3::keyed_hash(&key, format!("{listener}:{day}").as_bytes());
    let bytes = hash.as_bytes();
    let nameplate = 1_000_000 + u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 9_000_000;
    format!("{nameplate}-{}", hex::encode(&bytes[4..20])).parse().expect("a nameplate and a password")
}

/// The days a listener listens on at `now` (ms since the epoch): today's, and the neighbour within
/// `SKEW_MS` of midnight.
#[must_use]
pub fn listening_days(now: i64) -> Vec<i64> {
    let day = now.div_euclid(DAY_MS);
    let into = now.rem_euclid(DAY_MS);
    if into < SKEW_MS {
        vec![day, day - 1]
    } else if into >= DAY_MS - SKEW_MS {
        vec![day, day + 1]
    } else {
        vec![day]
    }
}

/// Milliseconds until `listening_days` changes.
#[must_use]
pub fn until_days_change(now: i64) -> i64 {
    let into = now.rem_euclid(DAY_MS);
    if into < SKEW_MS {
        SKEW_MS - into
    } else if into >= DAY_MS - SKEW_MS {
        DAY_MS - into
    } else {
        DAY_MS - SKEW_MS - into
    }
}

fn epoch_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn wrong_key(e: &Error) -> bool {
    use wyrmyon_wormhole::Error as W;
    matches!(e, Error::Wormhole(W::WrongCode | W::Tampered | W::Protocol(_)))
}

#[derive(Debug, Serialize, Deserialize)]
struct Hello {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum PairError {
    #[error("This is not a code.")]
    NotACode,
    #[error("Wrong code.")]
    WrongCode,
    #[error("This code is not for pairing a device.")]
    OtherApp,
    #[error("This is the same device.")]
    SameDevice,
    #[error("Could not connect: {0}")]
    Network(String),
}

impl From<Error> for PairError {
    fn from(e: Error) -> Self {
        match e {
            e if wrong_key(&e) => Self::WrongCode,
            Error::OtherApp(_) | Error::Refused(_) => Self::OtherApp,
            e => Self::Network(e.to_string()),
        }
    }
}

async fn receive_hello(channel: &Channel) -> Result<Hello, PairError> {
    match timeout(SILENCE, channel.receive()).await {
        Ok(Ok(Some(bytes))) => serde_json::from_slice(&bytes).map_err(|_| PairError::OtherApp),
        Ok(Ok(None)) => Err(PairError::Network("the other device left".into())),
        Ok(Err(e)) => Err(PairError::Network(e.to_string())),
        Err(_) => Err(PairError::Network("no answer".into())),
    }
}

async fn send_hello(channel: &Channel, hello: &Hello) -> Result<(), PairError> {
    channel.send(&serde_json::to_vec(hello).unwrap_or_default()).await.map_err(|e| PairError::Network(e.to_string()))
}

/// The device that shows a pairing code: one try, then the code is gone.
pub struct Pairing {
    host: Host,
}

impl Pairing {
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self { host: Host::new(settings, PAIR_WORDS) }
    }

    #[must_use]
    pub fn code(&self) -> String {
        self.host.code().to_string()
    }

    /// Waits for the other device, makes the secret both will keep, and gives it the name of this one.
    /// None when `cancel` finished first: the code is given back on the mailbox.
    pub async fn accept(self, me: &Device, cancel: impl Future<Output = ()>) -> Result<Option<Peer>, PairError> {
        let Some(channel) = self.host.accept_until(cancel).await? else {
            return Ok(None);
        };
        let secret = random_hex(32);
        let result = async {
            send_hello(&channel, &Hello { id: me.id.clone(), name: me.name.clone(), secret: Some(secret.clone()) }).await?;
            let theirs = receive_hello(&channel).await?;
            if theirs.id == me.id {
                return Err(PairError::SameDevice);
            }
            Ok(Peer { id: theirs.id, name: theirs.name, secret })
        }
        .await;
        channel.close().await;
        result.map(Some)
    }
}

/// The device that types the code shown by the other.
pub async fn pair_join(settings: &Settings, code: &str, me: &Device) -> Result<Peer, PairError> {
    let code = parse_code(code).map_err(|_| PairError::NotACode)?;
    let channel = wyrmyon_link::join(settings, code).await?;
    let result = async {
        let theirs = receive_hello(&channel).await?;
        let secret = theirs.secret.filter(|s| s.len() == 64).ok_or(PairError::OtherApp)?;
        send_hello(&channel, &Hello { id: me.id.clone(), name: me.name.clone(), secret: None }).await?;
        if theirs.id == me.id {
            return Err(PairError::SameDevice);
        }
        Ok(Peer { id: theirs.id, name: theirs.name, secret })
    }
    .await;
    channel.close().await;
    result
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Message {
    /// Listener to looker: what plays, again whenever it changes.
    Playing { snapshot: Value },
    /// Listener to looker: nothing plays any more.
    Nothing,
    /// Looker to listener: still deciding.
    Wait,
    /// Looker to listener: it carries on with it.
    Took,
}

impl Message {
    fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

type OnTaken = Box<dyn Fn(&Device) + Send + Sync>;

struct ListenerShared {
    me: String,
    settings: Settings,
    snapshot: watch::Sender<Option<Value>>,
    stop: watch::Sender<bool>,
    on_taken: OnTaken,
}

impl ListenerShared {
    async fn stopped(&self) {
        let _ = self.stop.subscribe().wait_for(|stop| *stop).await;
    }
}

/// The side that plays: while it has a snapshot, it listens on each paired device's code and tells
/// whoever asks what plays. Dropping it does not stop it: `stop` does.
pub struct Listener {
    shared: Arc<ListenerShared>,
}

impl Listener {
    /// Needs a Tokio runtime. `on_taken` hears of a device that carried on with what plays here.
    pub fn start(settings: Settings, me: &Device, peers: &[Peer], on_taken: impl Fn(&Device) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(ListenerShared {
            me: me.id.clone(),
            settings,
            snapshot: watch::Sender::new(None),
            stop: watch::Sender::new(false),
            on_taken: Box::new(on_taken),
        });
        for peer in peers {
            tokio::spawn(listen(shared.clone(), peer.clone()));
        }
        Self { shared }
    }

    /// What plays here, None for nothing: then nobody is listened for.
    pub fn playing(&self, snapshot: Option<Value>) {
        self.shared.snapshot.send_if_modified(|current| {
            let changed = *current != snapshot;
            *current = snapshot;
            changed
        });
    }

    pub fn stop(&self) {
        self.shared.stop.send_replace(true);
    }
}

/// The first device to come on one of `hosts`. Every host gives its code back on the mailbox once
/// `cancel` is set, which this sets itself when a device came or all failed: a dropped accept would
/// leave its claim, and the next look would find the mailbox crowded.
async fn accept_first(hosts: &[Host], cancel: &watch::Sender<bool>) -> Option<Result<Channel, Error>> {
    async fn one(host: &Host, cancel: &watch::Sender<bool>) -> Result<Option<Channel>, Error> {
        let mut cancelled = cancel.subscribe();
        let accepted = host
            .accept_until(async move {
                let _ = cancelled.wait_for(|c| *c).await;
            })
            .await;
        if matches!(accepted, Ok(Some(_))) {
            cancel.send_replace(true);
        }
        accepted
    }
    let (first, second) = tokio::join!(one(&hosts[0], cancel), async {
        match hosts.get(1) {
            Some(host) => Some(one(host, cancel).await),
            None => None,
        }
    });
    cancel.send_replace(true);
    let mut channel = None;
    let mut error = None;
    for accepted in std::iter::once(first).chain(second) {
        match accepted {
            Ok(Some(c)) if channel.is_none() => channel = Some(c),
            // Two devices at once on both days' codes: the second waits for the next look.
            Ok(Some(c)) => c.abort().await,
            Ok(None) => {}
            Err(e) => error = error.or(Some(e)),
        }
    }
    channel.map(Ok).or(error.map(Err))
}

async fn listen(shared: Arc<ListenerShared>, peer: Peer) {
    let mut snapshot = shared.snapshot.subscribe();
    loop {
        tokio::select! {
            r = snapshot.wait_for(Option::is_some) => if r.is_err() { return },
            () = shared.stopped() => return,
        }
        let now = epoch_ms();
        let hosts: Vec<Host> =
            listening_days(now).into_iter().map(|day| Host::with_code(shared.settings.clone(), derived_code(&peer.secret, &shared.me, day))).collect();
        let change = Duration::from_millis(u64::try_from(until_days_change(now)).unwrap_or(0));
        let cancel = watch::Sender::new(false);
        let mut done = cancel.subscribe();
        let (accepted, ()) = tokio::join!(accept_first(&hosts, &cancel), async {
            tokio::select! {
                _ = snapshot.wait_for(Option::is_none) => {}
                () = sleep(change) => {}
                () = shared.stopped() => {}
                _ = done.wait_for(|c| *c) => {}
            }
            cancel.send_replace(true);
        });
        if *shared.stop.borrow() {
            if let Some(Ok(channel)) = accepted {
                channel.close().await;
            }
            return;
        }
        match accepted {
            None => {}
            Some(Ok(channel)) => {
                tokio::spawn(serve(shared.clone(), peer.device(), channel));
            }
            Some(Err(e)) => {
                let wait = if wrong_key(&e) { LISTEN_AFTER_WRONG_KEY } else { LISTEN_AGAIN };
                log::info!("handoff: {} could not connect: {e}", peer.name);
                tokio::select! {
                    () = sleep(wait) => {}
                    () = shared.stopped() => return,
                }
            }
        }
    }
}

fn state(snapshot: Option<&Value>) -> Message {
    snapshot.map_or(Message::Nothing, |s| Message::Playing { snapshot: s.clone() })
}

async fn serve(shared: Arc<ListenerShared>, peer: Device, channel: Channel) {
    let mut snapshot = shared.snapshot.subscribe();
    let first = state(snapshot.borrow_and_update().as_ref());
    if channel.send(&first.encode()).await.is_err() {
        return channel.abort().await;
    }
    let mut keepalive = interval(KEEPALIVE);
    keepalive.set_missed_tick_behavior(MissedTickBehavior::Delay);
    keepalive.tick().await;
    let closing = loop {
        tokio::select! {
            received = timeout(SILENCE, channel.receive()) => match received {
                Ok(Ok(Some(bytes))) => {
                    if let Some(Message::Took) = Message::decode(&bytes) {
                        (shared.on_taken)(&peer);
                        break true;
                    }
                }
                Ok(Ok(None)) => break true,
                Ok(Err(_)) | Err(_) => break false,
            },
            Ok(()) = snapshot.changed() => {
                let message = state(snapshot.borrow_and_update().as_ref());
                if channel.send(&message.encode()).await.is_err() {
                    break false;
                }
            }
            _ = keepalive.tick() => {
                let message = state(snapshot.borrow().as_ref());
                if channel.send(&message.encode()).await.is_err() {
                    break false;
                }
            }
            () = shared.stopped() => break true,
        }
    };
    if closing {
        channel.close().await;
    } else {
        channel.abort().await;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Open,
    Took,
    Dismissed,
}

/// A paired device found playing, held open while this one decides.
pub struct Offer {
    pub peer: Device,
    snapshot: watch::Receiver<Option<Value>>,
    decision: watch::Sender<Decision>,
}

impl Offer {
    /// What the other device plays now; None once it stopped.
    #[must_use]
    pub fn snapshot(&self) -> Option<Value> {
        self.snapshot.borrow().clone()
    }

    /// Waits for the next snapshot the other device sends; false once the channel is gone.
    pub async fn changed(&mut self) -> bool {
        self.snapshot.changed().await.is_ok()
    }

    /// The snapshots to come, for whoever shows the offer: closed once the channel is gone.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<Option<Value>> {
        self.snapshot.clone()
    }

    /// Carries on with it here: the other device hears so, and the latest snapshot is returned.
    pub fn take(self) -> Option<Value> {
        self.decide(Decision::Took);
        self.snapshot()
    }

    /// Not taken: the channel closes.
    pub fn dismiss(self) {}

    fn decide(&self, decision: Decision) {
        self.decision.send_if_modified(|d| {
            let open = *d == Decision::Open;
            if open {
                *d = decision;
            }
            open
        });
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        self.decide(Decision::Dismissed);
    }
}

/// Asks `peer` what it plays, giving up after `wait`. None when it plays nothing or cannot be reached.
pub async fn look(settings: Settings, peer: &Peer, wait: Duration) -> Option<Offer> {
    let code = derived_code(&peer.secret, &peer.id, epoch_ms().div_euclid(DAY_MS));
    let channel = match wyrmyon_link::join_until(&settings, code, sleep(wait)).await {
        Ok(Some(channel)) => channel,
        Ok(None) => return None,
        Err(e) => {
            log::info!("handoff: {} could not be reached: {e}", peer.name);
            return None;
        }
    };
    let first = match timeout(SILENCE, channel.receive()).await {
        Ok(Ok(Some(bytes))) => Message::decode(&bytes),
        _ => None,
    };
    let Some(Message::Playing { snapshot }) = first else {
        channel.close().await;
        return None;
    };
    let (snapshot_tx, snapshot_rx) = watch::channel(Some(snapshot));
    let (decision_tx, decision_rx) = watch::channel(Decision::Open);
    tokio::spawn(hold(channel, snapshot_tx, decision_rx));
    Some(Offer { peer: peer.device(), snapshot: snapshot_rx, decision: decision_tx })
}

async fn hold(channel: Channel, snapshot: watch::Sender<Option<Value>>, mut decision: watch::Receiver<Decision>) {
    let mut keepalive = interval(KEEPALIVE);
    keepalive.set_missed_tick_behavior(MissedTickBehavior::Delay);
    keepalive.tick().await;
    let closing = loop {
        tokio::select! {
            r = async { decision.wait_for(|d| *d != Decision::Open).await.map(|d| *d) } => {
                if matches!(r, Ok(Decision::Took)) {
                    let _ = channel.send(&Message::Took.encode()).await;
                }
                break true;
            }
            received = timeout(SILENCE, channel.receive()) => match received {
                Ok(Ok(Some(bytes))) => match Message::decode(&bytes) {
                    Some(Message::Playing { snapshot: s }) => { snapshot.send_replace(Some(s)); }
                    Some(Message::Nothing) => { snapshot.send_replace(None); }
                    _ => {}
                },
                _ => break false,
            },
            _ = keepalive.tick() => {
                if channel.send(&Message::Wait.encode()).await.is_err() {
                    break false;
                }
            }
        }
    };
    if closing {
        channel.close().await;
    } else {
        channel.abort().await;
    }
}

/// The offers held open by the page, by the id of the device.
#[derive(Default)]
pub struct Offers(Mutex<HashMap<String, Offer>>);

impl Offers {
    pub fn put(&self, offer: Offer) {
        let old = self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(offer.peer.id.clone(), offer);
        drop(old);
    }

    pub fn take(&self, id: &str) -> Option<Offer> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(id)
    }

    pub fn clear(&self) {
        let all: Vec<Offer> = self.0.lock().unwrap_or_else(PoisonError::into_inner).drain().map(|(_, o)| o).collect();
        drop(all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_derived_code_is_private_reusable_and_the_same_on_both_devices() {
        let secret = "ab".repeat(32);
        let code = derived_code(&secret, "pc", 20_000);
        assert_eq!(code, derived_code(&secret, "pc", 20_000));
        assert!(code.is_reusable());
        let nameplate: u32 = code.nameplate().parse().unwrap();
        assert!((1_000_000..10_000_000).contains(&nameplate));
        assert_eq!(code.as_str().len(), 7 + 1 + 32);
        assert_ne!(code, derived_code(&secret, "phone", 20_000));
        assert_ne!(code, derived_code(&secret, "pc", 20_001));
        assert_ne!(code, derived_code(&"cd".repeat(32), "pc", 20_000));
    }

    #[test]
    fn near_midnight_the_neighbouring_day_is_listened_on_too() {
        let day = 20_000 * DAY_MS;
        assert_eq!(listening_days(day + DAY_MS / 2), vec![20_000]);
        assert_eq!(listening_days(day + 60_000), vec![20_000, 19_999]);
        assert_eq!(listening_days(day + DAY_MS - 60_000), vec![20_000, 20_001]);
        assert_eq!(until_days_change(day + DAY_MS / 2), DAY_MS / 2 - SKEW_MS);
        assert_eq!(until_days_change(day + 60_000), SKEW_MS - 60_000);
        assert_eq!(until_days_change(day + DAY_MS - 60_000), 60_000);
    }

    #[test]
    fn a_peer_keeps_its_secret_out_of_logs() {
        let peer = Peer { id: "x".into(), name: "PC".into(), secret: "s3cr3t".into() };
        assert!(!format!("{peer:?}").contains("s3cr3t"));
    }

    #[test]
    fn messages_are_tagged_json() {
        assert_eq!(Message::Took.encode(), br#"{"type":"took"}"#);
        let playing = Message::decode(br#"{"type":"playing","snapshot":{"v":1}}"#);
        assert!(matches!(playing, Some(Message::Playing { snapshot }) if snapshot["v"] == 1));
        assert!(Message::decode(br#"{"type":"later"}"#).is_none());
    }
}
