//! Handoff for the page: this device's paired devices (kept encrypted like the sources), the listener
//! that tells them what plays here, and the offers of the devices found playing when the page looks.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use nightglass_sync::handoff::{self, Device, Listener, Offers, Pairing, Peer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::watch;

use crate::sources;

#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    me: Device,
    peers: Vec<Peer>,
}

pub struct Handoff {
    file: PathBuf,
    stored: Mutex<Stored>,
    listener: Mutex<Option<Listener>>,
    /// What plays here, as the page last said: handed to a listener started later.
    snapshot: Mutex<Option<Value>>,
    offers: Arc<Offers>,
    /// Set to give up the pairing code shown.
    pairing: Mutex<Option<watch::Sender<bool>>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What another device sees of this one until the user renames it.
#[cfg(target_os = "android")]
fn default_name() -> String {
    "Android TV".into()
}

/// What another device sees of this one until the user renames it: the computer's name.
#[cfg(not(target_os = "android"))]
fn default_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|h| h.trim().to_owned())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "Nightglass".into())
}

fn load(path: &Path) -> Stored {
    let read = std::fs::read(path).ok().and_then(|sealed| match sources::protect(&sealed, false) {
        Ok(json) => serde_json::from_slice::<Stored>(&json).ok(),
        Err(e) => {
            log::error!("{}: {e}", path.display());
            None
        }
    });
    read.unwrap_or_else(|| Stored { me: Device::new(default_name()), peers: Vec::new() })
}

fn save(path: &Path, stored: &Stored) -> Result<(), String> {
    let json = serde_json::to_vec(stored).map_err(|e| e.to_string())?;
    let sealed = sources::protect(&json, true)?;
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

impl Handoff {
    fn save(&self) -> Result<(), String> {
        save(&self.file, &lock(&self.stored))
    }

    /// A listener for the paired devices of now; none without any. Needs the Tokio runtime.
    fn restart_listener(&self, app: &AppHandle) {
        let stored = lock(&self.stored).clone();
        let new = (!stored.peers.is_empty()).then(|| {
            let app = app.clone();
            let listener = Listener::start(handoff::handoff_settings(), &stored.me, &stored.peers, move |device| {
                let _ = app.emit("handoff-taken", device);
            });
            listener.playing(lock(&self.snapshot).clone());
            listener
        });
        if let Some(old) = std::mem::replace(&mut *lock(&self.listener), new) {
            old.stop();
        }
    }

    fn add_peer(&self, app: &AppHandle, peer: Peer) -> Result<Device, String> {
        let device = peer.device();
        {
            let mut stored = lock(&self.stored);
            stored.peers.retain(|p| p.id != peer.id);
            stored.peers.push(peer);
        }
        self.save()?;
        self.restart_listener(app);
        Ok(device)
    }
}

pub fn setup(app: &AppHandle) -> Result<(), String> {
    // On Android, this also tells the keystore where the app's files are.
    let dir = sources::file(app)?.parent().map(Path::to_path_buf).unwrap_or_default();
    let file = dir.join("devices.bin");
    let stored = load(&file);
    let first = !file.exists();
    let handoff = Handoff {
        file,
        stored: Mutex::new(stored),
        listener: Mutex::new(None),
        snapshot: Mutex::new(None),
        offers: Arc::new(Offers::default()),
        pairing: Mutex::new(None),
    };
    if first && let Err(e) = handoff.save() {
        log::info!("handoff: {e}");
    }
    app.manage(handoff);
    Ok(())
}

#[derive(Serialize)]
pub struct Devices {
    me: Device,
    peers: Vec<Device>,
}

#[tauri::command]
pub fn handoff_devices(handoff: State<'_, Handoff>) -> Devices {
    let stored = lock(&handoff.stored);
    Devices { me: stored.me.clone(), peers: stored.peers.iter().map(Peer::device).collect() }
}

/// The name the other devices show for this one; they learn it at the next pairing.
#[tauri::command]
pub fn handoff_rename(handoff: State<'_, Handoff>, name: String) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A name is needed.".into());
    }
    lock(&handoff.stored).me.name = name.chars().take(40).collect();
    handoff.save()
}

/// Shows a pairing code; `handoff-paired` (the device) or `handoff-pair-failed` (why) follow.
#[tauri::command]
pub async fn handoff_pair_start(app: AppHandle, handoff: State<'_, Handoff>) -> Result<String, String> {
    let pairing = Pairing::new(handoff::pair_settings());
    let code = pairing.code();
    let (cancel, mut cancelled) = watch::channel(false);
    if let Some(old) = lock(&handoff.pairing).replace(cancel) {
        old.send_replace(true);
    }
    let me = lock(&handoff.stored).me.clone();
    tauri::async_runtime::spawn(async move {
        let accepted = pairing
            .accept(&me, async move {
                let _ = cancelled.wait_for(|c| *c).await;
            })
            .await;
        let handoff = app.state::<Handoff>();
        match accepted {
            Ok(Some(peer)) => match handoff.add_peer(&app, peer) {
                Ok(device) => {
                    let _ = app.emit("handoff-paired", device);
                }
                Err(e) => {
                    let _ = app.emit("handoff-pair-failed", e);
                }
            },
            Ok(None) => {}
            Err(e) => {
                let _ = app.emit("handoff-pair-failed", e.to_string());
            }
        }
    });
    Ok(code)
}

#[tauri::command]
pub fn handoff_pair_cancel(handoff: State<'_, Handoff>) {
    if let Some(cancel) = lock(&handoff.pairing).take() {
        cancel.send_replace(true);
    }
}

/// Pairs with the device showing `code`. The error is a sentence for the user (`PairError`).
#[tauri::command]
pub async fn handoff_pair_join(app: AppHandle, handoff: State<'_, Handoff>, code: String) -> Result<Device, String> {
    let me = lock(&handoff.stored).me.clone();
    let peer = handoff::pair_join(&handoff::pair_settings(), &code, &me).await.map_err(|e| e.to_string())?;
    handoff.add_peer(&app, peer)
}

#[tauri::command]
pub async fn handoff_forget(app: AppHandle, handoff: State<'_, Handoff>, id: String) -> Result<(), String> {
    lock(&handoff.stored).peers.retain(|p| p.id != id);
    handoff.save()?;
    handoff.restart_listener(&app);
    Ok(())
}

/// What plays here, as the page describes it; null for nothing.
#[tauri::command]
pub async fn handoff_playing(app: AppHandle, handoff: State<'_, Handoff>, snapshot: Option<Value>) -> Result<(), String> {
    *lock(&handoff.snapshot) = snapshot.clone();
    let running = lock(&handoff.listener).is_some();
    if running {
        if let Some(listener) = lock(&handoff.listener).as_ref() {
            listener.playing(snapshot);
        }
    } else if !lock(&handoff.stored).peers.is_empty() {
        handoff.restart_listener(&app);
    }
    Ok(())
}

#[derive(Clone, Serialize)]
pub struct Offered {
    device: Device,
    /// Null once the other device stopped playing or left.
    snapshot: Option<Value>,
}

/// Asks every paired device what it plays, for up to `wait_ms`. Each one found is held open and its
/// later snapshots come as `handoff-offer`, until it is taken or dismissed.
#[tauri::command]
pub async fn handoff_look(app: AppHandle, handoff: State<'_, Handoff>, wait_ms: u64) -> Result<Vec<Offered>, String> {
    let peers = lock(&handoff.stored).peers.clone();
    let wait = Duration::from_millis(wait_ms.clamp(1_000, 60_000));
    let looks = peers.iter().map(|peer| handoff::look(handoff::handoff_settings(), peer, wait));
    let mut found = Vec::new();
    for offer in futures_join_all(looks).await.into_iter().flatten() {
        let device = offer.peer.clone();
        let snapshot = offer.snapshot();
        let mut updates = offer.watch();
        handoff.offers.put(offer);
        let app = app.clone();
        let shown = device.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let gone = updates.changed().await.is_err();
                let snapshot = if gone { None } else { updates.borrow_and_update().clone() };
                let _ = app.emit("handoff-offer", Offered { device: shown.clone(), snapshot });
                if gone {
                    break;
                }
            }
        });
        found.push(Offered { device, snapshot });
    }
    Ok(found)
}

/// All of `futures`, in order. A small `join_all`, to keep `futures` out of the dependencies.
async fn futures_join_all<F: Future>(futures: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let handles: Vec<_> = futures.into_iter().map(Box::pin).collect();
    let mut out = Vec::with_capacity(handles.len());
    let mut pending: Vec<_> = handles.into_iter().map(Some).collect();
    let mut results: Vec<Option<F::Output>> = (0..pending.len()).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut done = true;
        for (slot, result) in pending.iter_mut().zip(results.iter_mut()) {
            if let Some(f) = slot {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(r) => {
                        *result = Some(r);
                        *slot = None;
                    }
                    std::task::Poll::Pending => done = false,
                }
            }
        }
        if done { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
    .await;
    out.extend(results.into_iter().flatten());
    out
}

/// Carries on with what `id` plays: it hears so. Its latest snapshot, null if it stopped meanwhile.
#[tauri::command]
pub fn handoff_take(handoff: State<'_, Handoff>, id: String) -> Option<Value> {
    handoff.offers.take(&id).and_then(handoff::Offer::take)
}

/// Not taken: `id`, or every offer.
#[tauri::command]
pub fn handoff_dismiss(handoff: State<'_, Handoff>, id: Option<String>) {
    match id {
        Some(id) => drop(handoff.offers.take(&id)),
        None => handoff.offers.clear(),
    }
}
