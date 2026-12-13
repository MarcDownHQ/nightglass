//! Stream sync for the page: the session runs here, fed by the players' `mpv` and `tile` events; the
//! page says what they play and when the user takes them back, and hears `sync` events. A host passes on
//! what the relay keeps of its shared views; a follower plays what it gets through the relay too. Every member's relay
//! asks the others for a segment of a shared view it could not fetch in time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use bytes::Bytes;
use nightglass_core::{Held, RelayServer, Repair, Restream, lock};
use nightglass_sync::{Chunk, Coop, Grid, LocalView, MAIN, Player, Pool, Session, Sink, Status};

use crate::Opened;
use serde_json::Value;
use tokio::sync::Notify;
use tauri::{AppHandle, Emitter, Listener, Manager, State};

pub struct Syncing {
    session: Mutex<Option<Arc<Session>>>,
    /// Bumped by each new session and each stop: the status of an older session is not sent.
    generation: Arc<AtomicU64>,
    /// Wakes a join still waiting for its host when another session starts or the page stops.
    cancel: Notify,
    /// The pools of the shared views its players opened.
    pools: Arc<Pools>,
    /// A follower: the views the host passes on, as the relay serves them.
    restreams: Arc<Restreams>,
}

impl Syncing {
    fn new(relay: RelayServer, opened: Opened) -> Self {
        Self {
            session: Mutex::default(),
            generation: Arc::default(),
            cancel: Notify::new(),
            pools: Arc::new(Pools { relay: relay.clone(), opened }),
            restreams: Arc::new(Restreams { relay, feeds: Mutex::default() }),
        }
    }

    fn current(&self) -> Option<Arc<Session>> {
        lock(&self.session).clone()
    }

    fn replace(&self, session: Option<Session>) {
        self.pools.relay.keep_pools(session.is_some());
        let session = session.map(Arc::new);
        let repair = session.as_ref().map(|s| Arc::new(Repairs { session: Arc::downgrade(s), pools: self.pools.clone() }) as Arc<dyn Repair>);
        self.pools.relay.repair(repair);
        let old = std::mem::replace(&mut *lock(&self.session), session);
        if let Some(old) = old {
            old.stop();
        }
    }

    fn pools(&self) -> Arc<dyn Pool> {
        self.pools.clone()
    }

    fn coop(&self) -> Arc<dyn Coop> {
        self.pools.clone()
    }

    fn sink(&self) -> Arc<dyn Sink> {
        self.restreams.clone()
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
        lock(&self.restreams.feeds).clear();
    }
}

fn to_page(app: &AppHandle) -> impl Fn(&Status) + Send + std::marker::Sync + 'static {
    let app = app.clone();
    move |status| {
        let _ = app.emit("sync", status);
    }
}

/// What the page shows: its players in the grid's order, the one with the sound, and the grid. A follower adds the
/// host's views it cannot open.
#[derive(serde::Deserialize)]
pub struct Shows {
    views: Vec<LocalView>,
    main: Option<String>,
    grid: Option<Grid>,
    #[serde(default)]
    missing: Vec<String>,
}

impl Shows {
    fn report(self, session: &Session) {
        session.missing(self.missing);
        session.views(self.views, self.main, self.grid);
    }
}

/// The pools of the shared views this app's players opened through the relay.
struct Pools {
    relay: RelayServer,
    opened: Opened,
}

impl Pools {
    fn pool(&self, view: &str) -> Option<Arc<nightglass_core::Pool>> {
        self.relay.pool(&self.opened.get(view)?)
    }

    /// The view whose player opened the stream the relay serves under `token`.
    fn view_of(&self, token: &str) -> Option<String> {
        self.opened.view_where(|url| self.relay.token_of(url) == Some(token))
    }
}

impl Pool for Pools {
    fn chunks(&self, view: &str) -> Option<Vec<Chunk>> {
        let chunks: Vec<Chunk> = self.pool(view)?.chunks().into_iter().map(|h| Chunk { id: h.id, duration: h.duration }).collect();
        (!chunks.is_empty()).then_some(chunks)
    }

    fn chunk(&self, view: &str, id: i64) -> Option<Bytes> {
        self.pool(view)?.chunk(id)
    }
}

impl Coop for Pools {
    fn repaired(&self, view: &str, chunk: Chunk, body: Bytes) {
        if let Some(pool) = self.pool(view) {
            pool.keep(Held { id: chunk.id, duration: chunk.duration }, body);
        }
    }

    fn playhead(&self, view: &str, at: i64) {
        if let Some(pool) = self.pool(view) {
            pool.playhead(at);
        }
    }

    fn print(&self, view: &str, id: i64) -> Option<u64> {
        self.pool(view)?.print(id)
    }
}

/// The relay's wants, to the session running: for the view whose pool wants.
struct Repairs {
    session: Weak<Session>,
    pools: Arc<Pools>,
}

impl Repair for Repairs {
    fn want(&self, token: &str, held: Held) {
        if let (Some(session), Some(view)) = (self.session.upgrade(), self.pools.view_of(token)) {
            session.want(&view, Chunk { id: held.id, duration: held.duration });
        }
    }
}

/// A follower's views passed on, each a live stream the relay serves.
struct Restreams {
    relay: RelayServer,
    feeds: Mutex<HashMap<String, Restream>>,
}

impl Restreams {
    /// `with` the relay's stream of the host's `view`: made by its first chunk, or the first ask for its address.
    fn feed<R>(&self, view: &str, with: impl FnOnce(&Restream) -> R) -> R {
        with(lock(&self.feeds).entry(view.to_owned()).or_insert_with(|| self.relay.restream()))
    }
}

impl Sink for Restreams {
    fn chunk(&self, view: &str, chunk: Chunk, body: Bytes) {
        self.feed(view, |feed| feed.push(Held { id: chunk.id, duration: chunk.duration }, body));
    }

    fn ended(&self, view: &str) {
        lock(&self.feeds).remove(view);
    }
}

/// Manages the state and feeds the players' events to the session: the main player's, and each tile's.
pub fn setup(app: &AppHandle, relay: RelayServer, opened: Opened) {
    app.manage(Syncing::new(relay, opened));
    for name in ["mpv", "tile"] {
        let handle = app.clone();
        app.listen(name, move |event| {
            if let Some(session) = handle.state::<Syncing>().current()
                && let Ok(payload) = serde_json::from_str::<Value>(event.payload())
            {
                let view = match payload["tile"].as_u64() {
                    Some(i) => nightglass_sync::tile(usize::try_from(i).unwrap_or(usize::MAX)),
                    None => MAIN.to_owned(),
                };
                session.event(&view, &payload);
            }
        });
    }
}

/// The app's players, moved by a follower's session.
struct AppPlayer(AppHandle);

#[cfg(desktop)]
impl AppPlayer {
    fn run(&self, view: &str, what: &str, call: impl FnOnce(&crate::mpv::Mpv) -> Result<(), String>) {
        let done = match nightglass_sync::tile_index(view) {
            Some(i) => match self.0.state::<crate::tiles::Tiles>().mpv(i) {
                Some(mpv) => call(&mpv),
                None => return,
            },
            None => call(&self.0.state::<crate::mpv::Mpv>()),
        };
        if let Err(e) = done {
            log::info!("sync: {view} {what}: {e}");
        }
    }
}

/// One player: the host's view with the sound.
#[cfg(mobile)]
impl AppPlayer {
    fn run(&self, _view: &str, what: &'static str, call: impl FnOnce(&crate::android::Player) -> Result<(), String> + Send + 'static) {
        let app = self.0.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = call(&app.state::<crate::android::Player>()) {
                log::info!("sync: {what}: {e}");
            }
        });
    }
}

impl Player for AppPlayer {
    fn seek(&self, view: &str, absolute: i64) {
        self.run(view, "seek", move |p| p.seek_absolute(absolute));
    }

    fn speed(&self, view: &str, speed: f64) {
        self.run(view, "speed", move |p| p.set_speed(speed));
    }

    fn pause(&self, view: &str, paused: bool) {
        self.run(view, "pause", move |p| p.set("pause", if paused { "yes" } else { "no" }));
    }
}

#[tauri::command]
pub fn sync_words() -> [Vec<String>; 2] {
    nightglass_sync::session::code_words()
}

/// Starts hosting what `shows`: a new code, and the followers that join it. `share`: the views the relay keeps are
/// passed on to the followers that cannot open them.
#[tauri::command]
pub async fn sync_host(app: AppHandle, sync: State<'_, Syncing>, shows: Shows, share: Option<bool>) -> Result<Status, String> {
    let session = Session::host(nightglass_sync::settings(), share.unwrap_or(false).then(|| sync.pools()), Some(sync.coop()), sync.emitter(to_page(&app)));
    shows.report(&session);
    let status = session.status();
    sync.replace(Some(session));
    Ok(status)
}

/// A join given up for another session or a stop: the page asked for it and shows nothing.
const CANCELLED: &str = "Cancelled.";

/// Joins the host of `code` (words separated by spaces or hyphens). The error is a sentence for the user.
#[tauri::command]
pub async fn sync_join(app: AppHandle, sync: State<'_, Syncing>, code: String, shows: Shows) -> Result<Status, String> {
    sync.stop();
    let emit = sync.emitter(to_page(&app));
    let generation = sync.generation.load(Ordering::SeqCst);
    let cancelled = sync.cancel.notified();
    let session = tokio::select! {
        joined = Session::join(nightglass_sync::settings(), &code, AppPlayer(app.clone()), sync.sink(), Some(sync.coop()), emit) => joined.map_err(|e| e.to_string())?,
        () = cancelled => return Err(CANCELLED.into()),
    };
    if sync.generation.load(Ordering::SeqCst) != generation {
        session.stop();
        return Err(CANCELLED.into());
    }
    shows.report(&session);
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

/// What the page shows now: references the page builds and matches, a null stream for a player with nothing live.
#[tauri::command]
pub fn sync_views(sync: State<'_, Syncing>, shows: Shows) {
    if let Some(session) = sync.current() {
        shows.report(&session);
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

/// A host lets the views it shares be passed on, or stops passing them on.
#[tauri::command]
pub fn sync_share(sync: State<'_, Syncing>, share: bool) {
    if let Some(session) = sync.current() {
        session.share(share.then(|| sync.pools()));
    }
}

/// A follower: where its player opens the host's `view`, which the host passes on.
#[tauri::command]
pub async fn sync_restream_url(sync: State<'_, Syncing>, view: String) -> Result<String, String> {
    let url = sync.restreams.feed(&view, |feed| feed.url());
    url.await.map(String::from).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nightglass_sync::{Role, State as SyncState};

    #[test]
    fn a_stopped_session_says_nothing_more() {
        let sync = Syncing::new(RelayServer::new(nightglass_core::Http::new()), Opened::default());
        let said = Arc::new(Mutex::new(Vec::new()));
        let heard = said.clone();
        let emit = sync.emitter(move |s: &Status| heard.lock().unwrap().push(s.state));
        let status = Status::new(Role::Host, SyncState::Hosting);
        emit(&status);
        sync.stop();
        emit(&Status { state: SyncState::Ended, ..status.clone() });
        assert_eq!(*said.lock().unwrap(), [SyncState::Hosting]);
        let next = sync.emitter(|_| {});
        next(&status);
        emit(&status);
        assert_eq!(said.lock().unwrap().len(), 1, "a newer session mutes an older one");
    }

    #[test]
    fn a_repair_finds_the_view_whose_player_opened_its_token() {
        let relay = RelayServer::new(nightglass_core::Http::new());
        let (main, tile) = (relay.restream(), relay.restream());
        let opened = Opened::default();
        for (view, restream) in [(nightglass_sync::MAIN, &main), ("tile1", &tile)] {
            opened.set(view, tauri::async_runtime::block_on(restream.url()).unwrap().as_str());
        }
        let pools = Arc::new(Pools { relay: relay.clone(), opened: opened.clone() });
        let token = |view: &str| relay.token_of(&opened.get(view).unwrap()).unwrap().to_owned();
        assert_eq!(pools.view_of(&token("tile1")).as_deref(), Some("tile1"));
        assert_eq!(pools.view_of(&token(nightglass_sync::MAIN)).as_deref(), Some(nightglass_sync::MAIN));
        assert_eq!(pools.view_of("elsewhere"), None);
        let ended = Repairs { session: Weak::new(), pools };
        ended.want(&token("tile1"), Held { id: 0, duration: 2_000 });
    }
}
