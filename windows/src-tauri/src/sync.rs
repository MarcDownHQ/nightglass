//! Stream sync for the page: the session runs here, fed by the main player's `mpv` events; the page
//! says what it plays and when the user takes the player back, and hears `sync` events.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use nightglass_sync::{Player, Session, Status};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Listener, Manager, State};

#[derive(Default)]
pub struct Syncing {
    session: Mutex<Option<Arc<Session>>>,
    /// Bumped by each new session: the status of an older one is not sent.
    generation: AtomicU64,
}

impl Syncing {
    fn current(&self) -> Option<Arc<Session>> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn replace(&self, session: Option<Session>) {
        let old = std::mem::replace(&mut *self.session.lock().unwrap_or_else(PoisonError::into_inner), session.map(Arc::new));
        if let Some(old) = old {
            old.stop();
        }
    }

    /// The status callback of the next session.
    fn emitter(&self, app: &AppHandle) -> impl Fn(&Status) + Send + std::marker::Sync + 'static {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let app = app.clone();
        move |status| {
            if app.state::<Syncing>().generation.load(Ordering::SeqCst) == generation {
                let _ = app.emit("sync", status);
            }
        }
    }
}

/// Manages the state and feeds the main player's events to the session.
pub fn setup(app: &AppHandle) {
    app.manage(Syncing::default());
    let handle = app.clone();
    app.listen("mpv", move |event| {
        if let Some(session) = handle.state::<Syncing>().current()
            && let Ok(payload) = serde_json::from_str::<Value>(event.payload())
        {
            session.event(&payload);
        }
    });
}

/// The app's main player, moved by a follower's session.
struct AppPlayer(AppHandle);

#[cfg(desktop)]
impl AppPlayer {
    fn run(&self, what: &str, call: impl FnOnce(&crate::mpv::Mpv) -> Result<(), String>) {
        if let Err(e) = call(&self.0.state::<crate::mpv::Mpv>()) {
            log::info!("sync: {what}: {e}");
        }
    }
}

#[cfg(mobile)]
impl AppPlayer {
    fn run(&self, what: &'static str, call: impl FnOnce(&crate::android::Player) -> Result<(), String> + Send + 'static) {
        let app = self.0.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = call(&app.state::<crate::android::Player>()) {
                log::info!("sync: {what}: {e}");
            }
        });
    }
}

impl Player for AppPlayer {
    fn seek(&self, absolute: i64) {
        self.run("seek", move |p| p.seek_absolute(absolute));
    }

    fn speed(&self, speed: f64) {
        self.run("speed", move |p| p.set_speed(speed));
    }

    fn pause(&self, paused: bool) {
        self.run("pause", move |p| p.set("pause", if paused { "yes" } else { "no" }));
    }
}

/// Starts hosting: a new code, and the followers that join it.
#[tauri::command]
pub async fn sync_host(app: AppHandle, sync: State<'_, Syncing>, stream: Option<Value>) -> Result<Status, String> {
    let session = Session::host(nightglass_sync::settings(), sync.emitter(&app));
    session.stream(stream);
    let status = session.status();
    sync.replace(Some(session));
    Ok(status)
}

/// Joins the host of `code` (words separated by spaces or hyphens). The error is a sentence for the user.
#[tauri::command]
pub async fn sync_join(app: AppHandle, sync: State<'_, Syncing>, code: String, stream: Option<Value>) -> Result<Status, String> {
    sync.replace(None);
    let session = Session::join(nightglass_sync::settings(), &code, AppPlayer(app.clone()), sync.emitter(&app)).await.map_err(|e| e.to_string())?;
    session.stream(stream);
    let status = session.status();
    sync.replace(Some(session));
    Ok(status)
}

#[tauri::command]
pub fn sync_stop(sync: State<'_, Syncing>) {
    sync.replace(None);
}

/// The session running, after a reload of the page.
#[tauri::command]
pub fn sync_status(sync: State<'_, Syncing>) -> Option<Status> {
    sync.current().map(|s| s.status())
}

/// What the main player plays: a reference the page builds and matches, null for nothing live.
#[tauri::command]
pub fn sync_stream(sync: State<'_, Syncing>, stream: Option<Value>) {
    if let Some(session) = sync.current() {
        session.stream(stream);
    }
}

/// A follower took its player back (`true`), or follows the host again.
#[tauri::command]
pub fn sync_desync(sync: State<'_, Syncing>, desynced: bool) {
    if let Some(session) = sync.current() {
        session.desync(desynced);
    }
}

/// A host whose code was retired: a new one.
#[tauri::command]
pub fn sync_renew(sync: State<'_, Syncing>) {
    if let Some(session) = sync.current() {
        session.renew_code();
    }
}
