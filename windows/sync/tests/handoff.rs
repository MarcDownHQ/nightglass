use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nightglass_sync::handoff::{Device, Listener, PairError, Pairing, Peer, handoff_settings, look, pair_join, pair_settings};
use nightglass_sync::{Relays, Settings};
use serde_json::json;
use wyrmyon_testkit::MailboxServer;

fn local(server: &MailboxServer, settings: Settings) -> Settings {
    Settings { relay_url: server.url(), iroh_relays: Relays::Disabled, ..settings }
}

async fn until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The PC shows a code, the phone types it: each keeps the other with the same secret.
async fn pair(server: &MailboxServer, pc: &Device, phone: &Device) -> (Peer, Peer) {
    let pairing = Pairing::new(local(server, pair_settings()));
    let code = pairing.code();
    let joining = local(server, pair_settings());
    let typed = code.replace('-', " ");
    let (on_pc, on_phone) = tokio::join!(pairing.accept(pc, std::future::pending()), pair_join(&joining, &typed, phone));
    (on_pc.unwrap().unwrap(), on_phone.unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_pair_with_a_code_and_share_one_secret() {
    let server = MailboxServer::start().await;
    let pc = Device::new("PC".into());
    let phone = Device::new("Phone".into());
    let (on_pc, on_phone) = pair(&server, &pc, &phone).await;
    assert_eq!(on_pc.device(), phone);
    assert_eq!(on_phone.device(), pc);
    assert_eq!(on_pc.secret, on_phone.secret);
    assert_eq!(on_pc.secret.len(), 64);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_pairing_code_is_refused() {
    let server = MailboxServer::start().await;
    let pairing = Pairing::new(local(&server, pair_settings()));
    let nameplate = pairing.code().split('-').next().unwrap().to_owned();
    let pc = Device::new("PC".into());
    let phone = Device::new("Phone".into());
    let joining = local(&server, pair_settings());
    let guess = format!("{nameplate}-wrong-guess");
    let (on_pc, on_phone) = tokio::join!(pairing.accept(&pc, std::future::pending()), pair_join(&joining, &guess, &phone));
    assert!(matches!(on_pc, Err(PairError::WrongCode)));
    assert!(matches!(on_phone, Err(PairError::WrongCode)));
    assert!(matches!(pair_join(&local(&server, pair_settings()), "not a code", &phone).await, Err(PairError::NotACode)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pairing_code_given_up_is_released() {
    let server = MailboxServer::start().await;
    let pairing = Pairing::new(local(&server, pair_settings()));
    let gave_up = pairing.accept(&Device::new("PC".into()), tokio::time::sleep(Duration::from_millis(200))).await;
    assert!(gave_up.unwrap().is_none());
    assert_eq!(server.claimed_nameplates(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_starts_carries_on_with_what_the_other_plays() {
    let server = MailboxServer::start().await;
    let pc = Device::new("PC".into());
    let phone = Device::new("Phone".into());
    let (phone_on_pc, pc_on_phone) = pair(&server, &pc, &phone).await;

    let taken = Arc::new(Mutex::new(Vec::<Device>::new()));
    let heard = taken.clone();
    let listener = Listener::start(local(&server, handoff_settings()), &pc, &[phone_on_pc], move |d| heard.lock().unwrap().push(d.clone()));
    let film = json!({ "v": 1, "main": { "kind": "movie", "id": "42", "position": 600.0 } });
    listener.playing(Some(film.clone()));

    let mut offer = look(local(&server, handoff_settings()), &pc_on_phone, Duration::from_secs(30)).await.expect("the PC plays something");
    assert_eq!(offer.peer, pc);
    assert_eq!(offer.snapshot(), Some(film));

    // The film plays on while the phone decides: the phone sees where it is now.
    let later = json!({ "v": 1, "main": { "kind": "movie", "id": "42", "position": 615.0 } });
    listener.playing(Some(later.clone()));
    assert!(offer.changed().await);
    assert_eq!(offer.snapshot(), Some(later.clone()));

    assert_eq!(offer.take(), Some(later));
    until("the PC hears the phone took it", || taken.lock().unwrap().len() == 1).await;
    assert_eq!(taken.lock().unwrap()[0], phone);
    listener.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_offered_when_nothing_plays_or_the_device_is_not_paired() {
    let server = MailboxServer::start().await;
    let pc = Device::new("PC".into());
    let phone = Device::new("Phone".into());
    let (phone_on_pc, pc_on_phone) = pair(&server, &pc, &phone).await;
    let listener = Listener::start(local(&server, handoff_settings()), &pc, &[phone_on_pc], |_| {});

    // Nothing plays: the PC does not listen, the phone gives up.
    assert!(look(local(&server, handoff_settings()), &pc_on_phone, Duration::from_secs(2)).await.is_none());

    // A device that was never paired with the PC derives other codes and finds nothing.
    listener.playing(Some(json!({ "v": 1 })));
    let stranger = Peer { secret: "00".repeat(32), ..pc_on_phone.clone() };
    assert!(look(local(&server, handoff_settings()), &stranger, Duration::from_secs(2)).await.is_none());

    // Dismissed: the PC hears nothing taken and keeps listening for the next look.
    let offer = look(local(&server, handoff_settings()), &pc_on_phone, Duration::from_secs(30)).await.expect("the PC plays");
    offer.dismiss();
    assert!(look(local(&server, handoff_settings()), &pc_on_phone, Duration::from_secs(30)).await.is_some());
    listener.stop();
}
