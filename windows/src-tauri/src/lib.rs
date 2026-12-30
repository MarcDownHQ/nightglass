#[cfg(mobile)]
mod mobile;
#[cfg(any(target_os = "android", test))]
mod apk_update;
mod artwork;
mod cache;
mod details;
#[cfg(target_os = "linux")]
mod cast;
#[cfg(target_os = "linux")]
mod host_linux;
#[cfg(target_os = "macos")]
mod host_macos;
mod access;
#[cfg_attr(not(paywall), allow(dead_code))]
mod license;
#[cfg(desktop)]
mod migration;
#[cfg(desktop)]
mod mpv;
mod plugin_transfer;
mod plugin_update;
mod nearby;
mod settings;
mod settings_plugins;
mod sources;
mod sync;
#[cfg(desktop)]
mod tiles;
mod titles;
#[cfg(desktop)]
mod widevine;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(desktop)]
use mpv::Mpv;
use nightglass_core::{Catalog, Channel, Chapter, ConfigExt, Episode, Http, Info, IptvError, Movie, Playback, Programme, Prompt, Provider, ProviderInfo, Providers, RelayServer, Series, Sharing, Source, chapters_in_order, poolable, xmltv};
use nightglass_plugin_host::{PluginStatus, UpdateSource};
use qrcode::{QrCode, render::svg};
use tauri::async_runtime::RwLock;
use tauri::{AppHandle, Manager, State};
#[cfg(desktop)]
use tauri::{Emitter, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use url::Url;
use details::Details;
use titles::{Held, Shown, Titles};
#[cfg(desktop)]
use widevine::Widevine;
#[cfg(mobile)]
use mobile::Widevine;

// Multi-view needs several decoders drawing into windows of their own: not on a TV. The commands exist so the page's calls resolve.
#[cfg(mobile)]
mod tiles {
    #[tauri::command]
    pub fn tile_play() -> Result<(), String> {
        Err("Multi-view is not available on this device.".into())
    }
    #[tauri::command]
    pub fn tile_opens() -> bool {
        true
    }
    #[tauri::command]
    pub fn tile_leaves() {}
    #[tauri::command]
    pub fn tile_rect() -> Result<(), String> {
        Ok(())
    }
    #[tauri::command]
    pub fn tile_mute() -> Result<(), String> {
        Ok(())
    }
    #[tauri::command]
    pub fn tile_set() -> Result<(), String> {
        Ok(())
    }
    #[tauri::command]
    pub fn tile_close() -> Result<(), String> {
        Ok(())
    }
    #[tauri::command]
    pub fn tiles_mode() {}
}

/// A window's native handle, the parent of video windows: its HWND, its content NSView on macOS, or its video
/// layer on Linux.
#[cfg(desktop)]
macro_rules! native {
    ($window:expr) => {{
        #[cfg(windows)]
        let handle = $window.hwnd().map(|h| h.0 as isize);
        #[cfg(target_os = "macos")]
        let handle = $window.ns_view().map(|v| v as isize);
        #[cfg(target_os = "linux")]
        let handle = $window.default_vbox().and_then(|b| mpv::video_layer(&b).ok_or(tauri::Error::WindowNotFound));
        handle
    }};
}

/// The child window mpv draws into.
#[cfg(desktop)]
pub struct VideoHost(pub isize);

/// The main window, parent of the video windows.
#[cfg(desktop)]
pub struct MainWindow(pub isize);

/// How far back the guide keeps programmes: the replay window of most Xtream servers.
const PAST: i64 = 3 * 86_400;
/// A guide a day old still has a day to show.
const AHEAD: i64 = 2 * 86_400;

// mpv commands run off the main thread (`async`): on macOS and Linux, mpv's video output waits on the main thread, which would deadlock.
/// The address each of this app's players opened last, by view id (`nightglass_sync::MAIN`, `tile(i)`).
#[derive(Clone, Default)]
pub struct Opened(Arc<std::sync::Mutex<HashMap<String, String>>>);

#[tauri::command]
async fn stop_for_move(
    opened: State<'_, Opened>, relay: State<'_, RelayServer>, http: State<'_, Http>, url: String,
    app: AppHandle,
) -> Result<(), String> {
    let matches = || opened.get(nightglass_sync::MAIN).as_ref() == Some(&url);
    if !matches() { return Err("Playback changed".into()); }
    #[cfg(desktop)]
    {
        #[cfg(target_os = "linux")]
        if !app.state::<cast::Cast>().shutdown().await {
            return Err("Cast stream still active".into());
        }
        // Closing mpv's decoded pipe does not confirm that its provider worker has exited.
        if url.contains("nightglass-cdm://") { return Err("Cannot verify decoded stream shutdown".into()); }
        tauri::async_runtime::spawn_blocking(move || app.state::<Mpv>().stop_for_move()).await.map_err(|e| e.to_string())??;
    }
    #[cfg(mobile)]
    app.state::<mobile::Player>().stop_for_move(&relay).await?;
    http.stopped(nightglass_sync::MAIN);
    if !relay.retire(&url).await || !matches() { return Err("Playback changed or still active".into()); }
    Ok(())
}

impl Opened {
    pub fn set(&self, view: &str, url: &str) {
        nightglass_core::lock(&self.0).insert(view.to_owned(), url.to_owned());
    }

    pub fn get(&self, view: &str) -> Option<String> {
        nightglass_core::lock(&self.0).get(view).cloned()
    }

    /// The view whose player last opened an address that `matches`.
    pub fn view_where(&self, matches: impl Fn(&str) -> bool) -> Option<String> {
        nightglass_core::lock(&self.0).iter().find(|(_, url)| matches(url)).map(|(view, _)| view.clone())
    }
}

#[cfg(desktop)]
#[expect(clippy::too_many_arguments, reason = "each command passes its own few")]
#[tauri::command]
/// `options` are per-file mpv options, such as `start=93,sid=no`: they don't stick to the next file.
async fn mpv_play(_app: AppHandle, mpv: State<'_, Mpv>, http: State<'_, Http>, relay: State<'_, RelayServer>, opened: State<'_, Opened>, url: String, headers: HashMap<String, String>, options: Option<String>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if _app.state::<cast::Cast>().stop(None) {
        http.stopped(cast::VIEW);
    }
    let origin = relay.origin(&url);
    let player = _app.clone();
    let stop = async move {
        let stopped = tauri::async_runtime::spawn_blocking(move || player.state::<Mpv>().stop_within(20)).await;
        if let Ok(Err(e)) = stopped {
            log::warn!("mpv: stopping before the next stream: {e}");
        }
    };
    let Some(opening) = http.plays_in(nightglass_sync::MAIN, origin.clone(), stop).await else { return Ok(()) };
    opened.set(nightglass_sync::MAIN, &url);
    let options = mpv::with_decoded_options(&url, options.as_deref().unwrap_or(""), false);
    let options = options.as_str();
    let loaded = mpv.headers(&headers).and_then(|()| {
        mpv.set_clock(relay.new_load(&url));
        // mpv before 0.38 (the macOS build is 0.36) has no index argument: options come third there.
        mpv.command(&["loadfile", &url, "replace", "-1", options]).or_else(|_| mpv.command(&["loadfile", &url, "replace", options]))
    });
    if loaded.is_err() {
        http.ended(nightglass_sync::MAIN, |told| Some(told) == origin.as_ref());
    } else if !opening.wanted() {
        mpv.command(&["stop"])?;
    }
    loaded
}

#[cfg(desktop)]
#[tauri::command]
async fn mpv_command(_app: AppHandle, mpv: State<'_, Mpv>, http: State<'_, Http>, args: Vec<String>) -> Result<(), String> {
    let stops = args.first().is_some_and(|arg| arg == "stop");
    if stops {
        http.stopped(nightglass_sync::MAIN);
        #[cfg(target_os = "linux")]
        if _app.state::<cast::Cast>().stop(None) {
            http.stopped(cast::VIEW);
        }
    }
    mpv.command(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[cfg(desktop)]
#[tauri::command(async)]
fn mpv_set(mpv: State<'_, Mpv>, name: String, value: String) -> Result<(), String> {
    mpv.set(&name, &value)
}

/// Live HLS: to the picture shown at `ms` (milliseconds since the epoch) on the broadcaster's clock.
#[cfg(desktop)]
#[tauri::command(async)]
fn mpv_seek_absolute(mpv: State<'_, Mpv>, ms: i64) -> Result<(), String> {
    mpv.seek_absolute(ms)
}

#[cfg(desktop)]
#[tauri::command(async)]
fn mpv_speed(mpv: State<'_, Mpv>, speed: f64) -> Result<(), String> {
    mpv.set_speed(speed)
}

/// Where the video goes in the main window: x, y, width, height in physical pixels. The video window
/// itself moves, mpv's picture stays as it is: nothing to redraw, so it keeps up with a scrolling page.
#[cfg(desktop)]
#[tauri::command]
fn video_place(host: State<'_, VideoHost>, main: State<'_, MainWindow>, rect: [i32; 4]) {
    // In the PiP window it fills that window instead.
    if mpv::host_parent(host.0) == main.0 {
        mpv::move_host(host.0, rect);
    }
}

/// Picture in picture: a small window above the others that the video moves into, leaving the main window free.
#[cfg(desktop)]
#[tauri::command]
async fn pip_open(app: AppHandle) -> Result<(), String> {
    if app.get_webview_window("pip").is_some() {
        return Ok(());
    }
    // Linux: the window gets its video, and with it its GL context, before GTK first paints it. Otherwise WebKit's
    // first GL draw lands in the middle of a software-drawn frame, which compositors with explicit sync reject.
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(open_pip(&handle));
        })
        .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    }
    #[cfg(not(target_os = "linux"))]
    open_pip(&app)
}

#[cfg(desktop)]
fn open_pip(app: &AppHandle) -> Result<(), String> {
    let (w, h) = (480.0, 270.0);
    let mut builder = WebviewWindowBuilder::new(app, "pip", WebviewUrl::App("index.html".into()))
        .title("Nightglass")
        .inner_size(w, h)
        .min_inner_size(240.0, 135.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .maximizable(false);
    // Bottom right of the main window's screen, above the taskbar.
    if let Some(m) = app.get_webview_window("main").and_then(|m| m.current_monitor().ok().flatten()) {
        let k = m.scale_factor();
        let right = f64::from(m.position().x) / k + f64::from(m.size().width) / k;
        let bottom = f64::from(m.position().y) / k + f64::from(m.size().height) / k;
        builder = builder.position(right - w - 24.0, bottom - h - 64.0);
    }
    let pip = builder.build().map_err(|e| e.to_string())?;
    mpv::adopt_host(app.state::<VideoHost>().0, native!(pip).map_err(|e| e.to_string())?);
    Ok(())
}

/// Closes the PiP window; the video goes back on its way out (see `run`).
#[cfg(desktop)]
#[tauri::command]
async fn pip_close(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window("pip") {
        Some(pip) => pip.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[cfg(mobile)]
use mobile::{device, immersive, mpv_command, mpv_play, mpv_seek_absolute, mpv_set, mpv_speed, pip_close, pip_open, show_keyboard, video_place};

/// Write-locked while the plugins load, so commands wait for them rather than miss them.
struct Registry {
    dir: std::path::PathBuf,
    http: Http,
    host: Result<Arc<nightglass_plugin_host::Host>, String>,
    loaded: Arc<RwLock<Loaded>>,
}

struct Loaded {
    providers: Providers,
    plugins: Vec<PluginStatus>,
}

impl Loaded {
    async fn scan(host: Option<&nightglass_plugin_host::Host>, dir: &std::path::Path, http: &Http) -> Self {
        let mut providers = Providers::builtin(http);
        let plugins = match host {
            Some(host) => host.load_dir(dir, &mut providers).await,
            None => Vec::new(),
        };
        Loaded { providers, plugins }
    }
}

impl Registry {
    async fn get(&self, id: &str) -> Result<Arc<dyn Provider>, String> {
        self.loaded.read().await.providers.get(id).cloned().map_err(|e| e.to_string())
    }

    fn host(&self) -> Result<&nightglass_plugin_host::Host, String> {
        self.host.as_deref().map_err(Clone::clone)
    }

    /// Loads the folder again, in place of what was loaded.
    async fn reload(&self, remove: Option<&str>) -> Result<Plugins, String> {
        let mut loaded = self.loaded.write().await;
        if let Some(file) = remove {
            nightglass_plugin_host::uninstall(&self.dir, file).map_err(|e| e.to_string())?;
        }
        *loaded = Loaded::scan(self.host.as_deref().ok(), &self.dir, &self.http).await;
        Ok(Plugins { dir: self.dir.clone(), plugins: loaded.plugins.clone(), installed: vec![] })
    }
}

/// The plugins folder and what became of each file in it.
#[derive(serde::Serialize)]
struct Plugins {
    dir: std::path::PathBuf,
    plugins: Vec<PluginStatus>,
    installed: Vec<String>,
}

#[tauri::command]
async fn plugins(registry: State<'_, Registry>) -> Result<Plugins, String> {
    Ok(Plugins { dir: registry.dir.clone(), plugins: registry.loaded.read().await.plugins.clone(), installed: vec![] })
}

#[tauri::command]
async fn plugins_reload(registry: State<'_, Registry>) -> Result<Plugins, String> {
    registry.reload(None).await
}

#[tauri::command]
async fn plugin_inbox(_app: AppHandle) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    return _app.state::<mobile::Player>().plugin_inbox();
    #[cfg(not(target_os = "android"))]
    Ok(serde_json::Value::Null)
}

#[tauri::command]
async fn plugin_add(_app: AppHandle, registry: State<'_, Registry>, path: String) -> Result<Plugins, String> {
    #[cfg(target_os = "android")]
    return plugin_transfer::document(&_app, &registry, &path).await;
    #[cfg(not(target_os = "android"))]
    {
        let path = picked_file(&path);
        let bytes = tokio::fs::read(&path).await.map_err(|e| e.to_string())?;
        registry.install(&path, &bytes, Install::Add).await
    }
}

/// The iOS file picker answers with a `file:` address, the desktop ones with a path.
#[cfg(not(target_os = "android"))]
fn picked_file(picked: &str) -> std::path::PathBuf {
    Url::parse(picked).ok().filter(|url| url.scheme() == "file").and_then(|url| url.to_file_path().ok()).unwrap_or_else(|| picked.into())
}

enum Install<'a> {
    Add,
    Update(&'a PluginStatus, &'a semver::Version),
    Restore(&'a str),
}

impl Registry {
    /// Keep the validated instance. Compiling it and every other plugin again is costly on a TV.
    async fn install(&self, path: &std::path::Path, bytes: &[u8], mode: Install<'_>) -> Result<Plugins, String> {
        let file = path.file_name().and_then(|n| n.to_str()).filter(|n| n.ends_with(".wasm")).ok_or("not a .wasm file")?.to_owned();
        let update = UpdateSource::parse(bytes);
        if let Install::Update(old, version) = mode {
            let source = old.update.as_ref().ok_or(plugin_update::CHANGED)?;
            let candidate = update.as_ref().ok_or(plugin_update::INVALID)?;
            if &candidate.version != version || candidate.manifest != source.manifest {
                return Err(plugin_update::INVALID.into());
            }
        }
        let provider = self.host()?.load_bytes(path, bytes).await?;
        let info = provider.info().clone();
        if let Install::Restore(id) = mode && info.id != id {
            return Err("The plugin does not match the saved provider.".into());
        }
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| e.to_string())?;
        let staged = tempfile::NamedTempFile::new_in(&self.dir).map_err(|e| e.to_string())?.into_temp_path();
        tokio::fs::write(&staged, bytes).await.map_err(|e| e.to_string())?;
        let mut loaded = self.loaded.write().await;
        if let Install::Update(old, _) = mode
            && (!loaded.plugins.contains(old) || old.id.as_ref() != Some(&info.id) || old.file != file
                || tokio::fs::read(self.dir.join(&file)).await.ok().and_then(|b| UpdateSource::parse(&b)) != old.update)
        {
            return Err(plugin_update::CHANGED.into());
        }
        if let Ok(existing) = loaded.providers.get(&info.id) {
            match loaded.plugins.iter().find(|p| p.id.as_deref() == Some(info.id.as_str())) {
                Some(p) if p.file == file => {}
                Some(p) => return Err(format!("{} is already installed as {}.", info.name, p.file)),
                None => return Err(format!("{} is built in.", existing.info().name)),
            }
        }
        let mut providers = Providers::builtin(&self.http);
        for p in &loaded.plugins {
            if let Some(id) = &p.id {
                if p.file == file {
                    if *id != info.id {
                        return Err(format!("{file} belongs to another provider."));
                    }
                } else {
                    providers.add(loaded.providers.get(id).map_err(|e| e.to_string())?.clone())?;
                }
            }
        }
        providers.add(provider)?;
        let destination = self.dir.join(&file);
        if matches!(mode, Install::Restore(_)) {
            staged.persist_noclobber(destination).map_err(|e| e.to_string())?;
        } else {
            staged.persist(destination).map_err(|e| e.to_string())?;
        }
        loaded.providers = providers;
        loaded.plugins.retain(|p| p.file != file);
        loaded.plugins.push(PluginStatus { file, id: Some(info.id.clone()), provider: Some(info.name), error: None, update });
        loaded.plugins.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(Plugins { dir: self.dir.clone(), plugins: loaded.plugins.clone(), installed: vec![info.id] })
    }
}

#[tauri::command]
async fn plugin_remove(registry: State<'_, Registry>, file: String) -> Result<Plugins, String> {
    registry.reload(Some(&file)).await
}

/// The source types the add form offers, and what each one asks for.
#[tauri::command]
async fn providers(registry: State<'_, Registry>) -> Result<Vec<ProviderInfo>, String> {
    Ok(registry.loaded.read().await.providers.infos())
}

#[tauri::command]
async fn sources_load(app: AppHandle, http: State<'_, Http>) -> Result<Vec<Source>, String> {
    // The page has just loaded: what an earlier one played is over.
    http.stopped(nightglass_sync::MAIN);
    sources::load(&sources::file(&app)?)
}

#[tauri::command]
fn sources_save(app: AppHandle, sources: Vec<Source>) -> Result<(), String> {
    sources::save(&sources::file(&app)?, &sources)
}

/// A command's error as the page gets it: a message, `{ prompt }` when a plugin waits for the user, or
/// `{ protected: "off" }` when an encrypted stream waits for protected content to be allowed, or `{ message, provider }`
/// when the provider itself said no or could not be reached.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Failure {
    Message(String),
    ActionRequired { prompt: Box<Prompt> },
    #[cfg(desktop)]
    ProtectedOff { protected: &'static str },
    Provider { message: String, provider: Trouble },
}

/// What went wrong with a provider, for the page to decide when it may be asked again (`Trouble` in `errors.ts`).
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Trouble {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    /// Seconds the server asks to wait.
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after: Option<u64>,
}

impl Trouble {
    fn of(e: &IptvError) -> Option<Self> {
        let (status, retry_after) = match *e {
            IptvError::Http(status) => (Some(status), None),
            IptvError::Later { status, seconds } => (Some(status), Some(seconds)),
            _ => (None, None),
        };
        let kind = match (e, status) {
            (_, Some(401 | 403 | 407)) => "refused",
            (_, Some(429 | 458 | 509)) => "busy",
            (_, Some(400..500)) => "missing",
            (_, Some(_)) | (IptvError::BadResponse(_), _) => "server",
            (IptvError::AuthFailed, _) => "credentials",
            (IptvError::Inactive(_), _) => "inactive",
            (IptvError::Network(_), _) => "network",
            _ => return None,
        };
        Some(Trouble { kind, status, retry_after })
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Message(message)
    }
}

impl From<IptvError> for Failure {
    fn from(e: IptvError) -> Self {
        match e {
            IptvError::ActionRequired(prompt) => Failure::ActionRequired { prompt },
            e => match Trouble::of(&e) {
                Some(provider) => Failure::Provider { message: e.to_string(), provider },
                None => Failure::Message(e.to_string()),
            },
        }
    }
}

// shortcut: off Android, whole catalogs cross the IPC bridge as JSON; page them as in titles.rs if a provider's tens of thousands of entries get slow.
#[expect(clippy::too_many_arguments, reason = "the page's own few, and what they act on")]
#[tauri::command]
/// `reduced` turns the small channel list (French, known US and Spanish ones) on or off; only Xtream filters, and it
/// is on by default on Android.
async fn catalog(app: AppHandle, registry: State<'_, Registry>, titles: State<'_, Titles>, details: State<'_, Details>, source: Source, reduced: Option<bool>, automatic: Option<bool>, progress: tauri::ipc::Channel<nightglass_core::CatalogProgress>) -> Result<Shown, Failure> {
    let mut refresh = cache::Refresh::start(source.cache_key(), "catalog");
    let mut config = source.config.clone();
    if let Some(on) = reduced {
        config.insert(nightglass_core::REDUCED.into(), on.to_string());
    }
    let provider = registry.get(&source.provider).await?;
    provider.recall(&config, None);
    let report = |update| {
        let _ = progress.send(update);
    };
    let asked = provider.catalog_with_progress(&config, &report);
    let catalog = tokio::select! {
        result = async { if automatic == Some(true) { nightglass_core::by_app(asked).await } else { asked.await } } => result?,
        _ = &mut refresh.cancelled => return Err(Failure::Message("Catalog refresh cancelled".into())),
    };
    if automatic != Some(true) {
        details.forget(app.clone(), &source);
    }
    if titles::paged() {
        let held = Arc::new(Held::new(catalog));
        refresh.commit(|| {
            titles.set(source.cache_key(), held.clone());
            Ok(())
        })?;
        let shown = held.shown();
        keep_catalog(app, refresh, move |refresh, app| {
            held.fold_names();
            refresh.write(app, "catalog", held.catalog())
        });
        return Ok(shown);
    }
    let copy = catalog.clone();
    keep_catalog(app, refresh, move |refresh, app| refresh.write(app, "catalog", &copy));
    Ok(catalog.into())
}

fn keep_catalog(app: AppHandle, mut refresh: cache::Refresh, write: impl FnOnce(&mut cache::Refresh, &AppHandle) -> Result<(), String> + Send + 'static) {
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = write(&mut refresh, &app) {
            log::warn!("catalog cache: {e}");
        }
    });
}

/// The catalog the source returned last time, if any.
#[tauri::command]
async fn catalog_cached(app: AppHandle, registry: State<'_, Registry>, titles: State<'_, Titles>, source: Source) -> Result<Option<Shown>, String> {
    let id = source.cache_key();
    let key = id.clone();
    let provider = registry.get(&source.provider).await.ok();
    if let Some(provider) = &provider {
        provider.recall(&source.config, None);
    }
    // A source removed during the read must not come back.
    let mut restore = cache::Refresh::start(id.clone(), "restore");
    let read = move || {
        let catalog: Catalog = cache::read(&app, "catalog", &id)?;
        if let Some(provider) = provider {
            provider.recall(&source.config, catalog.account.as_ref());
        }
        if !titles::paged() {
            return Some((catalog.into(), None));
        }
        let held = Held::new(catalog);
        Some((held.shown(), Some(Arc::new(held))))
    };
    let Some((shown, held)) = tauri::async_runtime::spawn_blocking(read).await.map_err(|e| e.to_string())? else { return Ok(None) };
    if let Some(held) = held {
        restore.commit(|| {
            titles.restore(key, held.clone());
            Ok(())
        })?;
        tauri::async_runtime::spawn_blocking(move || held.fold_names());
    }
    Ok(Some(shown))
}

/// Unix ms at which the list and the guide kept under `id` were written. A date the page has can be of one that never was.
#[tauri::command]
fn cached_at(app: AppHandle, id: String) -> [Option<i64>; 2] {
    ["catalog", "guide"].map(|kind| cache::written(&app, kind, &id))
}

/// The guide the source returned last time, without the programmes that have ended.
#[tauri::command]
async fn guide_cached(app: AppHandle, id: String) -> Result<Option<Guide>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut guide: Guide = cache::read(&app, "guide", &id)?;
        let now = unix_now();
        guide.retain(|_, list| {
            list.retain(|p| p.end > now - PAST);
            !list.is_empty()
        });
        Some(guide)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cache_drop(app: AppHandle, titles: State<'_, Titles>, details: State<'_, Details>, id: String) {
    details.drop(&id);
    cache::drop(&app, &id);
    titles.drop(&id);
}

/// The source under `id` was turned off: nothing more is asked of it, and what it brought leaves the memory, not the disk.
#[tauri::command]
fn source_rest(titles: State<'_, Titles>, details: State<'_, Details>, id: String) {
    details.drop(&id);
    cache::stop(&id);
    titles.drop(&id);
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

type Guide = HashMap<String, Vec<Programme>>;

/// For providers whose links are short-lived (Stalker), asked at play time; the others return the stream as is.
#[tauri::command]
/// `shown` is the picture's height on screen when smaller than the player: a multi-view tile.
/// `share`: the user lets the views it shares be passed on, so a shareable clear stream plays through the relay, which
/// keeps its last minute.
async fn stream_url(registry: State<'_, Registry>, relay: State<'_, RelayServer>, widevine: State<'_, Widevine>, source: Source, channel: Channel, shown: Option<u32>, share: Option<bool>) -> Result<PlayerInput, Failure> {
    let provider = registry.get(&source.provider).await?;
    let playback = provider.stream_url(&source.config, &channel).await?;
    let sharing = if share == Some(true) && poolable(&playback) && provider.shareable(&source.config, &channel).await { Sharing::Allowed } else { Sharing::Off };
    playable(&relay, &widevine, provider, source, &channel.headers, playback, shown, sharing).await
}

/// What mpv opens: one address, the playback's tracks joined into it. `link` is the stream's own address, to copy.
#[derive(serde::Serialize)]
struct PlayerInput {
    url: String,
    headers: HashMap<String, String>,
    link: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    chapters: Vec<Chapter>,
    #[cfg(mobile)]
    #[serde(skip_serializing_if = "Option::is_none")]
    drm: Option<mobile::NativeDrm>,
    #[cfg(mobile)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<nightglass_core::Track>,
}

fn merge_headers(playback: &mut Playback, headers: &HashMap<String, String>) {
    for (name, value) in headers {
        if !playback.headers.keys().any(|k| k.eq_ignore_ascii_case(name)) {
            playback.headers.insert(name.clone(), value.clone());
        }
    }
}

/// `headers` are the channel's own. The name the source gives the app comes last.
pub(crate) fn dress(playback: &mut Playback, headers: &HashMap<String, String>, config: &nightglass_core::Config) {
    merge_headers(playback, headers);
    if let Some(agent) = config.agent() {
        merge_headers(playback, &HashMap::from([("User-Agent".into(), agent.into())]));
    }
}

/// Provider headers take precedence. Android plays encrypted media directly and sends
/// license requests through the provider. Desktop decrypts protected streams in its relay.
#[expect(clippy::too_many_arguments, reason = "each command passes its own few")]
async fn playable(relay: &RelayServer, widevine: &Widevine, provider: Arc<dyn Provider>, source: Source, headers: &HashMap<String, String>, mut playback: Playback, shown: Option<u32>, sharing: Sharing) -> Result<PlayerInput, Failure> {
    dress(&mut playback, headers, &source.config);
    let link = playback.url.to_string();
    let chapters = chapters_in_order(std::mem::take(&mut playback.chapters));
    #[cfg(target_os = "ios")]
    if playback.drm.is_some() {
        return Err(Failure::Message("Widevine is unavailable on iOS.".into()));
    }
    #[cfg(mobile)]
    let drm = if let Some(drm) = playback.drm.take() {
        let _ = shown;
        Some(widevine.prepare(provider.clone(), source.config.clone(), playback.url.clone(), drm).await?)
    } else {
        None
    };
    #[cfg(desktop)]
    if playback.drm.is_some() {
        let cdm = widevine.cdm().ok_or(Failure::ProtectedOff { protected: "off" })?;
        playback = widevine.open(&cdm, provider, source.config, playback, shown).await?;
        return Ok(PlayerInput { url: playback.player_url(), headers: playback.headers, link, chapters });
    }
    let needs_proxy = cfg!(target_os = "ios") && (playback.url.scheme() == "http" || !playback.headers.is_empty());
    if playback.relay.is_some() || sharing == Sharing::Allowed || needs_proxy {
        playback = relay.relay(provider, source.config, playback, sharing).await.map_err(|e| e.to_string())?;
    }
    Ok(PlayerInput {
        #[cfg(mobile)]
        url: playback.url.to_string(),
        #[cfg(desktop)]
        url: playback.player_url(),
        headers: playback.headers,
        link,
        chapters,
        #[cfg(mobile)]
        drm,
        #[cfg(mobile)]
        tracks: playback.tracks,
    })
}

#[tauri::command]
async fn movie_url(registry: State<'_, Registry>, relay: State<'_, RelayServer>, widevine: State<'_, Widevine>, source: Source, movie: Movie) -> Result<PlayerInput, Failure> {
    let provider = registry.get(&source.provider).await?;
    let playback = provider.movie_url(&source.config, &movie).await?;
    playable(&relay, &widevine, provider, source, &HashMap::new(), playback, None, Sharing::Off).await
}

#[tauri::command]
async fn episode_url(registry: State<'_, Registry>, relay: State<'_, RelayServer>, widevine: State<'_, Widevine>, source: Source, series: Series, episode: Episode) -> Result<PlayerInput, Failure> {
    let provider = registry.get(&source.provider).await?;
    let playback = provider.episode_url(&source.config, &series, &episode).await?;
    playable(&relay, &widevine, provider, source, &HashMap::new(), playback, None, Sharing::Off).await
}

/// Whether the account has a connection left for a video that was just turned away.
#[tauri::command]
async fn connections(registry: State<'_, Registry>, source: Source) -> Result<Option<nightglass_core::Connections>, Failure> {
    Ok(nightglass_core::by_app(registry.get(&source.provider).await?.connections(&source.config)).await?)
}

/// A series' episodes, asked for when its page opens. `again`: those known did not play.
#[tauri::command]
async fn episodes(app: AppHandle, registry: State<'_, Registry>, details: State<'_, Details>, source: Source, series: Series, again: bool) -> Result<Vec<Episode>, Failure> {
    let provider = registry.get(&source.provider).await?;
    Ok(details.of(app, &source, format!("episodes:{}", series.id), again, provider.episodes(&source.config, &series)).await?)
}

/// What the provider says about a film (Xtream only; other sources have nothing more than the list).
#[tauri::command]
async fn movie_info(app: AppHandle, registry: State<'_, Registry>, details: State<'_, Details>, source: Source, movie: Movie) -> Result<Info, Failure> {
    let provider = registry.get(&source.provider).await?;
    Ok(details.of(app, &source, format!("movie:{}", movie.id), false, provider.movie_info(&source.config, &movie)).await?)
}

#[tauri::command]
async fn series_info(app: AppHandle, registry: State<'_, Registry>, details: State<'_, Details>, source: Source, series: Series) -> Result<Info, Failure> {
    let provider = registry.get(&source.provider).await?;
    Ok(details.of(app, &source, format!("series:{}", series.id), false, provider.series_info(&source.config, &series)).await?)
}

/// Opens an address in the system's own app: on a TV, a YouTube trailer opens the YouTube app.
#[cfg(mobile)]
use mobile::open_url;
#[cfg(desktop)]
#[tauri::command]
fn open_url(url: Url) -> Result<(), String> {
    open_link(url)
}

/// Programmes from 3 days ago (for replay) to 2 days ahead, grouped by `xmltv::epg_key` and sorted. Only `keys` are kept when given.
/// `cache` is the source cache key to keep the guide under for the next launch, `agent` the name its source gives the app.
#[tauri::command]
async fn guide(app: AppHandle, http: State<'_, Http>, url: Url, keys: Vec<String>, cache: Option<String>, agent: Option<String>) -> Result<Guide, Failure> {
    let mut refresh = cache.map(|id| cache::Refresh::start(id, "guide"));
    // Guides run to hundreds of MB: written to disk as they download, then read from there.
    let http = http.named(&agent.map(|agent| (nightglass_core::AGENT.to_owned(), agent)).into_iter().collect());
    let asked = nightglass_core::by_app(http.to_disk(&url));
    let file = match &mut refresh {
        Some(refresh) => tokio::select! {
            file = asked => file?,
            _ = &mut refresh.cancelled => return Err(Failure::Message("Guide refresh cancelled".into())),
        },
        None => asked.await?,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let now = unix_now();
        let wanted: HashSet<String> = keys.into_iter().collect();
        let mut out: Guide = HashMap::new();
        let programmes = xmltv::parse_file(&file.path, now - PAST..=now + AHEAD, None).map_err(|e| e.to_string())?;
        for p in programmes {
            let key = xmltv::epg_key(&p.channel);
            if wanted.is_empty() || wanted.contains(&key) {
                out.entry(key).or_default().push(p);
            }
        }
        for list in out.values_mut() {
            list.sort_by_key(|p| p.start);
        }
        if let Some(mut refresh) = refresh {
            if let Err(e) = refresh.write(&app, "guide", &out) {
                log::warn!("guide cache: {e}");
            }
            // The guide's own channel list, to match a channel by hand.
            if let Err(e) = xmltv::channels_file(&file.path).map_err(|e| e.to_string()).and_then(|c| refresh.write(&app, "epgchannels", &c)) {
                log::warn!("guide channels cache: {e}");
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The channels the source's guide describes, (id, name), as last downloaded.
#[tauri::command]
async fn guide_channels(app: AppHandle, id: String) -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(move || cache::read(&app, "epgchannels", &id).unwrap_or_default())
        .await
        .map_err(|e| e.to_string())
}

/// A past programme, from the servers that keep them.
#[tauri::command]
async fn catchup_url(registry: State<'_, Registry>, relay: State<'_, RelayServer>, widevine: State<'_, Widevine>, source: Source, channel: Channel, start: i64, end: i64) -> Result<PlayerInput, Failure> {
    let provider = registry.get(&source.provider).await?;
    let playback = provider.catchup_url(&source.config, &channel, start, end).await?;
    playable(&relay, &widevine, provider, source, &channel.headers, playback, None, Sharing::Off).await
}

/// Encode the original link locally, including any provider-supplied activation parameters.
#[tauri::command]
fn link_qr(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || !parsed.has_host() {
        return None;
    }
    qr_svg(url)
}

fn qr_svg(url: &str) -> Option<String> {
    Some(QrCode::new(url).ok()?.render::<svg::Color>().min_dimensions(320, 320).build())
}

const SUPPORT_DRAFT: &str = concat!("mailto:support@marcdown.dev?subject=Nightglass%20", env!("CARGO_PKG_VERSION"));

#[tauri::command]
fn support_qr() -> Option<String> {
    qr_svg(SUPPORT_DRAFT)
}

#[tauri::command(async)]
fn support_email(_app: AppHandle) -> Result<(), String> {
    #[cfg(mobile)]
    return _app.state::<mobile::Player>().support_email();
    #[cfg(desktop)]
    launch_url(SUPPORT_DRAFT)
}

/// A link a plugin gave, in the system browser: http(s) only.
#[cfg(mobile)]
#[tauri::command(async)]
fn open_link(player: State<'_, mobile::Player>, url: Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("not a web address: {url}"));
    }
    mobile::open_url(player, url.to_string())
}

/// A link a plugin gave, in the system browser: http(s) only.
#[cfg(desktop)]
#[tauri::command]
fn open_link(url: Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("not a web address: {url}"));
    }
    launch_url(url.as_str())
}

#[cfg(desktop)]
fn launch_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let (program, before) = ("rundll32", Some("url.dll,FileProtocolHandler"));
    #[cfg(target_os = "macos")]
    let (program, before) = ("open", None::<&str>);
    #[cfg(target_os = "linux")]
    let (program, before) = ("xdg-open", None::<&str>);
    let mut child = std::process::Command::new(program).args(before).arg(url).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Only the TS files created in the app recording directory, newest first.
#[tauri::command(async)]
fn recordings(app: AppHandle) -> Result<Vec<String>, String> {
    let dir = app.path().video_dir().map_err(|e| e.to_string())?.join("Nightglass");
    let Ok(files) = std::fs::read_dir(dir) else { return Ok(Vec::new()) };
    let mut list = Vec::new();
    for entry in files.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_file()) && entry.path().extension().is_some_and(|ext| ext == "ts")
            && let Ok(meta) = entry.metadata() && meta.len() > 0 {
            list.push((meta.modified().ok(), entry.path().to_string_lossy().into_owned()));
        }
    }
    list.sort_unstable_by_key(|row| std::cmp::Reverse(row.0));
    Ok(list.into_iter().map(|(_, path)| path).collect())
}

/// Where a recording goes: `Videos\Nightglass\<name>.ts`, the folder made if needed.
#[tauri::command]
fn record_path(app: AppHandle, name: String) -> Result<String, String> {
    let dir = app.path().video_dir().map_err(|e| e.to_string())?.join("Nightglass");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    Ok(dir.join(format!("{}.ts", safe.trim())).to_string_lossy().into_owned())
}

/// What the user typed as a playlist, guide or portal address: a URL, or (with `files`) a path to a local file.
#[tauri::command]
fn parse_location(input: String, files: bool) -> Result<Url, String> {
    let input = input.trim();
    let path = std::path::Path::new(input);
    if files && path.is_absolute() {
        return Url::from_file_path(path).map_err(|_| format!("Invalid path: {input}"));
    }
    match Url::parse(input) {
        Ok(u) if matches!(u.scheme(), "http" | "https") || (files && u.scheme() == "file") => Ok(u),
        _ => Err("Invalid URL".into()),
    }
}

#[cfg(desktop)]
#[derive(Clone, Copy)]
struct StoreManaged(bool);

#[cfg(desktop)]
fn store_managed() -> bool {
    if cfg!(feature = "store-managed") {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        objc2_foundation::NSBundle::mainBundle()
            .appStoreReceiptURL()
            .is_some_and(|url| url.to_file_path().is_none_or(|path| path.try_exists().unwrap_or(true)))
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(desktop)]
#[tauri::command]
fn app_updates_enabled(managed: State<'_, StoreManaged>) -> bool {
    !managed.0
}

/// A computer: neither a television nor a touch screen, and a window with no system bars over it.
#[cfg(desktop)]
#[tauri::command]
fn device() -> serde_json::Value {
    serde_json::json!({ "tv": false, "insets": null })
}

#[cfg(desktop)]
#[tauri::command]
fn immersive(on: bool, landscape: bool) {
    let _ = (on, landscape);
}

#[cfg(desktop)]
#[tauri::command]
fn show_keyboard() {}

/// macOS and Linux replace the installed app without restarting it, unlike the Windows installer.
#[cfg(desktop)]
#[tauri::command]
fn relaunch(app: AppHandle) {
    app.restart();
}

/// Debug-only test hooks, read from the environment (see `src/lib/automation.ts`).
#[tauri::command]
fn automation() -> HashMap<String, String> {
    if !cfg!(debug_assertions) {
        return HashMap::new();
    }
    std::env::vars().filter(|(k, _)| k.starts_with("NG_")).collect()
}

fn load_plugins(dir: std::path::PathBuf, data: std::path::PathBuf, http: &Http) -> Registry {
    let host = nightglass_plugin_host::Host::new(http).map(|host| Arc::new(host.with_data_dir(data))).map_err(|e| format!("{e:#}"));
    if let Err(e) = &host {
        log::error!("plugin host: {e}");
    }
    let loaded = Arc::new(RwLock::new(Loaded { providers: Providers::builtin(http), plugins: Vec::new() }));
    let mut guard = loaded.clone().try_write_owned().expect("unshared lock");
    let (scan_http, folder, started) = (http.clone(), dir.clone(), host.clone().ok());
    tauri::async_runtime::spawn(async move {
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::warn!("{}: {e}", folder.display());
        }
        *guard = Loaded::scan(started.as_deref(), &folder, &scan_http).await;
    });
    Registry { dir, http: http.clone(), host, loaded }
}

#[cfg(desktop)]
fn desktop_setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let window = app.get_webview_window("main").expect("main window");
    let main = native!(window)?;
    let host = mpv::video_host(main);
    #[cfg(windows)]
    let dll = app.path().resource_dir()?.join("libmpv-2.dll");
    // In Contents/Frameworks, or lib/macos in dev builds: see build.rs.
    #[cfg(target_os = "macos")]
    let dll = std::path::PathBuf::from("@rpath/libmpv.dylib");
    #[cfg(target_os = "linux")]
    let dll = std::path::PathBuf::from("libmpv.so.2");
    app.manage(Mpv::new(&dll, host)?);
    app.manage(VideoHost(host));
    app.manage(MainWindow(main));
    app.manage(tiles::MpvDll(dll));
    app.manage(tiles::Tiles::default());
    let handle = app.handle().clone();
    std::thread::spawn(move || handle.state::<Mpv>().pump(&handle, "mpv", None));
    Ok(())
}

/// Ends every playback when access to it ends.
#[cfg(all(paywall, desktop))]
fn stop_all(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    app.state::<cast::Cast>().stop(None);
    let _ = app.state::<Mpv>().command(&["stop"]);
    for index in 0..tiles::MAX {
        if let Some(mpv) = app.state::<tiles::Tiles>().mpv(index) {
            let _ = mpv.command(&["stop"]);
        }
    }
}

#[cfg(all(paywall, target_os = "ios"))]
fn stop_all(app: &AppHandle) {
    let _ = app.state::<mobile::Player>().stop();
}

#[cfg(desktop)]
fn window_event(window: &tauri::Window, event: &WindowEvent) {
    match event {
        // In the PiP window, the video window fills it. In the main one the page places it (`video_place`).
        WindowEvent::Resized(size) if window.label() == "pip" => {
            if let Some(host) = window.try_state::<VideoHost>()
                && native!(window).is_ok_and(|h| mpv::host_parent(host.0) == h)
            {
                mpv::resize_host(host.0, size.width, size.height);
            }
        }
        // The video comes home before the PiP window goes: destroyed with it, mpv would lose where it draws.
        WindowEvent::CloseRequested { .. } if window.label() == "pip" => {
            mpv::adopt_host(window.state::<VideoHost>().0, window.state::<MainWindow>().0);
            let _ = window.emit_to("main", "pip-closed", ());
        }
        // The PiP window alone would keep the app running.
        WindowEvent::Destroyed if window.label() == "main" => window.app_handle().exit(0),
        _ => {}
    }
}

#[cfg(mobile)]
fn window_event(_: &tauri::Window, _: &tauri::WindowEvent) {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = {
        let managed = store_managed();
        let builder = builder.plugin(migration::plugin()).manage(StoreManaged(managed));
        if managed { builder } else { builder.plugin(tauri_plugin_updater::Builder::new().build()) }
    };
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_fs::init());
    #[cfg(mobile)]
    let builder = builder.plugin(mobile::plugin());
    #[cfg(target_os = "linux")]
    let builder = builder.manage(cast::Cast::default());
    builder
        .manage(nearby::Nearby::default())
        .manage(settings::Pending::default())
        .manage(Titles::default())
        .manage(Details::default())
        .register_asynchronous_uri_scheme_protocol(artwork::SCHEME, artwork::serve)
        .manage(plugin_transfer::Transfers::default())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;
            } else if cfg!(target_os = "android") {
                // Only what an account was asked, in the system log: other messages can name a stream's address.
                let log = tauri_plugin_log::Builder::default()
                    .level(log::LevelFilter::Off)
                    .level_for(nightglass_core::ACCOUNT_LOG, log::LevelFilter::Info)
                    .targets([tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout)]);
                app.handle().plugin(log.build())?;
            }
            #[cfg(desktop)]
            desktop_setup(app)?;
            let http = Http::new();
            let app_data = app.path().app_data_dir()?;
            http.journal().keep(app_data.join("requests.log"));
            app.manage(load_plugins(app_data.join("plugins"), app_data.join("plugin-data"), &http));
            let relay = RelayServer::new(http.clone());
            let opened = Opened::default();
            app.manage(relay.clone());
            app.manage(opened.clone());
            #[cfg(desktop)]
            app.manage(Widevine::new(app_data.join("widevine"), Arc::new(relay.clone())));
            #[cfg(mobile)]
            app.manage(Widevine(relay.clone()));
            app.manage(artwork::Artwork::new(http.clone(), app.path().app_cache_dir()?.join("artwork")));
            app.manage(http);
            sync::setup(app.handle(), relay, opened);
            access::setup(app.handle())?;
            Ok(())
        })
        .on_window_event(window_event)
        .invoke_handler(tauri::generate_handler![
            access::access,
            stop_for_move,
            nearby::nearby_enable,
            nearby::nearby_peers,
            nearby::nearby_peer,
            mpv_play,
            mpv_command,
            mpv_set,
            mpv_seek_absolute,
            mpv_speed,
            video_place,
            pip_open,
            pip_close,
            device,
            immersive,
            show_keyboard,
            providers,
            plugins,
            plugins_reload,
            #[cfg(target_os = "android")]
            mobile::android_migration,
            #[cfg(target_os = "android")]
            mobile::android_exit,
            #[cfg(mobile)]
            mobile::hold_reminders,
            plugin_inbox,
            plugin_add,
            plugin_update::plugin_check,
            plugin_update::plugin_update,
            plugin_transfer::plugin_url,
            plugin_transfer::plugin_pair,
            plugin_transfer::plugin_receive,
            plugin_transfer::plugin_finish,
            plugin_remove,
            #[cfg(target_os = "macos")]
            sources::keychain_prepare,
            sources_load,
            sources_save,
            catalog,
            catalog_cached,
            titles::titles,
            guide_cached,
            cached_at,
            cache_drop,
            source_rest,
            stream_url,
            #[cfg(target_os = "linux")]
            cast::cast_list,
            #[cfg(target_os = "linux")]
            cast::cast_prepare,
            #[cfg(target_os = "linux")]
            cast::cast_run,
            #[cfg(target_os = "linux")]
            cast::cast_stop,
            movie_url,
            episode_url,
            connections,
            episodes,
            movie_info,
            series_info,
            open_url,
            guide,
            guide_channels,
            catchup_url,
            record_path,
            recordings,
            settings::settings_export,
            settings::connection_report,
            settings::settings_import,
            settings::settings_finish,
            tiles::tile_opens,
            tiles::tile_leaves,
            tiles::tile_play,
            tiles::tile_rect,
            tiles::tile_mute,
            tiles::tile_set,
            tiles::tile_close,
            tiles::tiles_mode,
            parse_location,
            open_link,
            link_qr,
            support_qr,
            support_email,
            automation,
            #[cfg(desktop)]
            app_updates_enabled,
            #[cfg(desktop)]
            relaunch,
            #[cfg(target_os = "android")]
            apk_update::commands::apk_update_check,
            #[cfg(target_os = "android")]
            apk_update::commands::apk_update_install,
            #[cfg(desktop)]
            widevine::widevine_status,
            #[cfg(desktop)]
            widevine::widevine_install,
            #[cfg(desktop)]
            widevine::widevine_remove,
            sync::sync_words,
            sync::sync_host,
            sync::sync_join,
            sync::sync_stop,
            sync::sync_status,
            sync::sync_views,
            sync::sync_desync,
            sync::sync_renew,
            sync::sync_share,
            sync::sync_restream_url
        ])
        .build(tauri::generate_context!())
        .expect("error while building Nightglass")
        .run(|_app, _event| {
            #[cfg(target_os = "linux")]
            if matches!(_event, tauri::RunEvent::Exit) {
                let _ = tauri::async_runtime::block_on(_app.state::<cast::Cast>().shutdown());
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(desktop, feature = "store-managed"))]
    #[test]
    fn store_build_skips_the_updater_without_a_receipt() {
        assert!(store_managed());
    }

    #[test]
    fn a_stream_keeps_its_own_name_before_the_one_its_source_gives() {
        let config = nightglass_core::Config::from([(nightglass_core::AGENT.to_owned(), "Source".to_owned())]);
        let agents = |own: &[(&str, &str)], channel: &[(&str, &str)]| {
            let headers = |list: &[(&str, &str)]| list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
            let mut playback = Playback { headers: headers(own), ..Url::parse("http://panel.test/1.ts").unwrap().into() };
            dress(&mut playback, &headers(channel), &config);
            playback.headers.into_iter().filter(|(name, _)| name.eq_ignore_ascii_case("User-Agent")).map(|(_, agent)| agent).collect::<Vec<_>>()
        };
        assert_eq!(agents(&[], &[("Referer", "r")]), ["Source"]);
        assert_eq!(agents(&[], &[("user-agent", "Channel")]), ["Channel"]);
        assert_eq!(agents(&[("User-Agent", "Provider")], &[("User-Agent", "Channel")]), ["Provider"]);

        for broken in ["x\r\nX-Other: 1".to_owned(), "x".repeat(513), String::new()] {
            let mut playback = Playback::from(Url::parse("http://panel.test/1.ts").unwrap());
            dress(&mut playback, &HashMap::new(), &nightglass_core::Config::from([(nightglass_core::AGENT.to_owned(), broken)]));
            assert!(playback.headers.is_empty(), "{:?}", playback.headers);
        }
    }

    #[cfg(unix)]
    #[test]
    fn picked_files_are_paths_or_file_addresses() {
        assert_eq!(picked_file("file:///tmp/my%20plugin.wasm"), std::path::Path::new("/tmp/my plugin.wasm"));
        assert_eq!(picked_file("/tmp/my plugin.wasm"), std::path::Path::new("/tmp/my plugin.wasm"));
    }

    #[test]
    fn support_draft_contains_only_the_inbox_and_app_version() {
        let expected = format!("mailto:support@marcdown.dev?subject=Nightglass%20{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(SUPPORT_DRAFT, expected);
        assert!(support_qr().unwrap().contains("<svg"));
        assert!(link_qr(SUPPORT_DRAFT).is_none());
    }

    #[test]
    fn qr_codes_only_for_web_links_that_fit() {
        assert!(link_qr("https://example.org/tv?user_code=1234-5678&lang=fr").unwrap().contains("<svg"));
        assert!(link_qr("javascript:alert(1)").is_none());
        assert!(link_qr("file:///example").is_none());
        assert!(link_qr(&format!("https://example.org/{}", "a".repeat(4096))).is_none());
    }

    #[test]
    fn a_prompt_reaches_the_page_as_an_object_other_errors_as_text() {
        let prompt = Prompt { message: "Sign in".into(), url: None, code: Some("WDJB-MJHT".into()), retry_in: Some(5) };
        let json = serde_json::to_value(Failure::from(IptvError::ActionRequired(Box::new(prompt)))).unwrap();
        assert_eq!(json, serde_json::json!({"prompt": {"message": "Sign in", "url": null, "code": "WDJB-MJHT", "retryIn": 5}}));
        assert_eq!(serde_json::to_value(Failure::from(IptvError::Plugin("trap".into()))).unwrap(), "The plugin failed: trap");
    }

    #[test]
    fn a_providers_trouble_reaches_the_page_with_its_kind() {
        let kind = |e: IptvError| serde_json::to_value(Failure::from(e)).unwrap()["provider"]["kind"].as_str().map(String::from);
        for (e, expected) in [
            (IptvError::AuthFailed, "credentials"),
            (IptvError::Inactive("Expired".into()), "inactive"),
            (IptvError::Http(403), "refused"),
            (IptvError::Http(404), "missing"),
            (IptvError::Http(458), "busy"),
            (IptvError::Http(502), "server"),
            (IptvError::BadResponse("<html>".into()), "server"),
            (IptvError::Network("dns".into()), "network"),
        ] {
            assert_eq!(kind(e.clone()).as_deref(), Some(expected), "{e}");
        }
        let busy = serde_json::to_value(Failure::from(IptvError::Later { status: 429, seconds: 90 })).unwrap();
        assert_eq!(busy, serde_json::json!({"message": "The server answered 429.", "provider": {"kind": "busy", "status": 429, "retryAfter": 90}}));
    }

    #[test]
    fn protected_content_off_reaches_the_page_as_an_object() {
        assert_eq!(serde_json::to_value(Failure::ProtectedOff { protected: "off" }).unwrap(), serde_json::json!({"protected": "off"}));
        assert_eq!(serde_json::to_value(Failure::from(IptvError::Drm("not implemented yet".into()))).unwrap(), "Protected playback failed: not implemented yet");
    }
}
