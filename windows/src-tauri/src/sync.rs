//! Stream sync for the page: the session runs here, fed by the main player's `mpv` events; the page
//! says what it plays and when the user takes the player back, and hears `sync` events.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use nightglass_sync::{Player, Session, Status, StreamRef};
use serde_json::Value;
use tokio::sync::Notify;
use tauri::{AppHandle, Emitter, Listener, Manager, State};

#[derive(Default)]
pub struct Syncing {
    session: Mutex<Option<Arc<Session>>>,
    /// Bumped by each new session and each stop: the status of an older session is not sent.
    generation: Arc<AtomicU64>,
    /// Wakes a join still waiting for its host when another session starts or the page stops.
    cancel: Notify,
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

    fn bump(&self) -> u64 {
        self.cancel.notify_waiters();
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The status callback of the next session: `emit`, until another session starts or this one stops.
    fn emitter(&self, emit: impl Fn(&Status) + Send + std::marker::Sync + 'static) -> impl Fn(&Status) + Send + std::marker::Sync + 'static {
        let generation = self.bump();
        let current = self.generation.clone();
        move |status| {
            if current.load(Ordering::SeqCst) == generation {
                emit(status);
            }
        }
    }

    /// Ends the session: its last words (followers gone, the end of a follow) stay unsent.
    fn stop(&self) {
        self.bump();
        self.replace(None);
    }
}

fn to_page(app: &AppHandle) -> impl Fn(&Status) + Send + std::marker::Sync + 'static {
    let app = app.clone();
    move |status| {
        let _ = app.emit("sync", status);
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
pub async fn sync_host(app: AppHandle, sync: State<'_, Syncing>, stream: Option<StreamRef>) -> Result<Status, String> {
    let session = Session::host(nightglass_sync::settings(), sync.emitter(to_page(&app)));
    session.stream(stream);
    let status = session.status();
    sync.replace(Some(session));
    Ok(status)
}

/// A join given up for another session or a stop: the page asked for it and shows nothing.
const CANCELLED: &str = "Cancelled.";

/// Joins the host of `code` (words separated by spaces or hyphens). The error is a sentence for the user.
#[tauri::command]
pub async fn sync_join(app: AppHandle, sync: State<'_, Syncing>, code: String, stream: Option<StreamRef>) -> Result<Status, String> {
    sync.stop();
    let emit = sync.emitter(to_page(&app));
    let generation = sync.generation.load(Ordering::SeqCst);
    let cancelled = sync.cancel.notified();
    let session = tokio::select! {
        joined = Session::join(nightglass_sync::settings(), &code, AppPlayer(app.clone()), emit) => joined.map_err(|e| e.to_string())?,
        () = cancelled => return Err(CANCELLED.into()),
    };
    if sync.generation.load(Ordering::SeqCst) != generation {
        session.stop();
        return Err(CANCELLED.into());
    }
    session.stream(stream);
    let status = session.status();
    sync.replace(Some(session));
    Ok(status)
}

#[tauri::command]
pub fn sync_stop(sync: State<'_, Syncing>) {
    sync.stop();
}

/// The session running, after a reload of the page.
#[tauri::command]
pub fn sync_status(sync: State<'_, Syncing>) -> Option<Status> {
    sync.current().map(|s| s.status())
}

/// What the main player plays: a reference the page builds and matches, null for nothing live.
#[tauri::command]
pub fn sync_stream(sync: State<'_, Syncing>, stream: Option<StreamRef>) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use nightglass_sync::{Role, State as SyncState};

    #[test]
    fn a_stopped_session_says_nothing_more() {
        let sync = Syncing::default();
        let said = Arc::new(Mutex::new(Vec::new()));
        let heard = said.clone();
        let emit = sync.emitter(move |s: &Status| heard.lock().unwrap().push(s.state));
        let status = Status { role: Role::Host, state: SyncState::Hosting, code: None, followers: 0, stream: None, reason: None };
        emit(&status);
        sync.stop();
        emit(&Status { state: SyncState::Ended, ..status.clone() });
        assert_eq!(*said.lock().unwrap(), [SyncState::Hosting]);
        let next = sync.emitter(|_| {});
        next(&status);
        emit(&status);
        assert_eq!(said.lock().unwrap().len(), 1, "a newer session mutes an older one");
    }
}
