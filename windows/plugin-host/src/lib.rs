//! Providers compiled to WebAssembly components against `contract/wit/provider.wit`. Every call runs in a
//! fresh instance with no files, sockets or environment: HTTP goes through `Http::send`.

mod convert;
mod storage;
mod update;
pub use update::UpdateSource;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use nightglass_core::{BoxFuture, Catalog, CatalogProgress, Channel, Config, Episode, Http, IptvError, LicenseRequest, Media, Movie, Playback, Provider, ProviderInfo, Providers, Result, Series};
use serde::Serialize;
use url::Url;
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Engine, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../../contract/wit",
        world: "provider",
        imports: { default: async },
        exports: { default: async },
    });
}

/// The interfaces a plugin exports only when it needs them, looked up one by one.
mod optional {
    wasmtime::component::bindgen!({
        path: "../../contract/wit",
        inline: "
            package nightglass:host;
            world optional {
                export nightglass:provider/filter@0.6.2;
                export nightglass:provider/license@0.6.2;
                export nightglass:provider/sharing@0.6.2;
                export nightglass:provider/progressive@0.6.2;
            }
        ",
        world: "nightglass:host/optional",
        exports: { default: async },
        with: { "nightglass:provider/types": crate::bindings::nightglass::provider::types },
    });
}

/// Plugins built for 0.5.0, whose types are the same as today's but which export `filter` and `license` from the world.
mod v0_5 {
    wasmtime::component::bindgen!({
        path: "wit/0.5.0",
        world: "provider",
        imports: { default: async },
        exports: { default: async },
        with: { "nightglass:provider/types": crate::bindings::nightglass::provider::types },
    });
}

use bindings::nightglass::provider::{http as wit_http, log as wit_log, storage as wit_storage, types as wit};
use optional::exports::nightglass::provider::{filter as wit_filter, license as wit_license, progressive as wit_progressive, sharing as wit_sharing};
use v0_5::nightglass::provider::{http as old_http, log as old_log, storage as old_storage};
use storage::Storage;

const MEMORY: usize = 256 << 20;
const CALL_TIMEOUT: Duration = Duration::from_secs(300);
const DESCRIBE_TIMEOUT: Duration = Duration::from_secs(10);
/// A segment the player is waiting for.
const FILTER_TIMEOUT: Duration = Duration::from_secs(30);
/// A license the CDM is waiting for, before the player can start.
const LICENSE_TIMEOUT: Duration = Duration::from_secs(30);
const SHARING_TIMEOUT: Duration = Duration::from_secs(10);
const EPOCH: Duration = Duration::from_millis(10);

struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
    http: Http,
    storage: Arc<Storage>,
    plugin: String,
    /// The provider id once `describe` has given it: storage is keyed by it, and refused before.
    keys: Option<String>,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl wit::Host for State {}

impl wit_http::Host for State {
    async fn send(&mut self, request: wit_http::Request) -> std::result::Result<wit_http::Response, wit::Error> {
        let url = Url::parse(&request.url).map_err(|_| wit::Error::Network(format!("invalid URL {}", request.url)))?;
        let request = nightglass_core::Request {
            method: request.method, url, headers: request.headers, body: request.body, browser: request.browser.map(convert::browser),
        };
        #[cfg(not(target_os = "android"))]
        let result = self.http.send(request).await;
        // Android's certificate verifier attaches to the JVM, which requires the native thread stack.
        // Leave the Wasmtime fiber first. Dropping the set cancels the request if the guest times out.
        #[cfg(target_os = "android")]
        let result = {
            let http = self.http.clone();
            let mut tasks = tokio::task::JoinSet::new();
            tasks.spawn(async move { http.send(request).await });
            tasks.join_next().await.expect("one request").map_err(|e| wit::Error::Network(e.to_string()))?
        };
        let response = result.map_err(convert::to_wit_error)?;
        Ok(wit_http::Response { status: response.status, headers: response.headers, body: response.body })
    }
}

impl wit_storage::Host for State {
    async fn get(&mut self, key: String) -> Option<String> {
        let (storage, plugin) = (self.storage.clone(), self.keys.clone()?);
        blocking(move || storage.get(&plugin, &key)).await.flatten()
    }

    async fn set(&mut self, key: String, value: String, ttl: Option<u32>, persist: bool) -> std::result::Result<(), String> {
        let (storage, plugin) = (self.storage.clone(), self.keys.clone().ok_or("no storage during describe")?);
        blocking(move || storage.set(&plugin, key, value, ttl, persist)).await.unwrap_or_else(|| Err("storage failed".into()))
    }

    async fn delete(&mut self, key: String) {
        let Some(plugin) = self.keys.clone() else { return };
        let storage = self.storage.clone();
        blocking(move || storage.delete(&plugin, &key)).await;
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(f).await.ok()
}

impl wit_log::Host for State {
    async fn log(&mut self, level: wit_log::Level, message: String) {
        let level = match level {
            wit_log::Level::Debug => log::Level::Debug,
            wit_log::Level::Info => log::Level::Info,
            wit_log::Level::Warn => log::Level::Warn,
            wit_log::Level::Error => log::Level::Error,
        };
        log::log!(level, "plugin {}: {message}", self.plugin);
    }
}

impl old_http::Host for State {
    async fn send(&mut self, r: old_http::Request) -> std::result::Result<old_http::Response, wit::Error> {
        let request = wit_http::Request { method: r.method, url: r.url, headers: r.headers, body: r.body, browser: r.browser };
        let response = wit_http::Host::send(self, request).await?;
        Ok(old_http::Response { status: response.status, headers: response.headers, body: response.body })
    }
}

impl old_storage::Host for State {
    async fn get(&mut self, key: String) -> Option<String> {
        wit_storage::Host::get(self, key).await
    }

    async fn set(&mut self, key: String, value: String, ttl: Option<u32>, persist: bool) -> std::result::Result<(), String> {
        wit_storage::Host::set(self, key, value, ttl, persist).await
    }

    async fn delete(&mut self, key: String) {
        wit_storage::Host::delete(self, key).await
    }
}

impl old_log::Host for State {
    async fn log(&mut self, level: old_log::Level, message: String) {
        let level = match level {
            old_log::Level::Debug => wit_log::Level::Debug,
            old_log::Level::Info => wit_log::Level::Info,
            old_log::Level::Warn => wit_log::Level::Warn,
            old_log::Level::Error => wit_log::Level::Error,
        };
        wit_log::Host::log(self, level, message).await
    }
}

/// Compiles and runs plugins. One per app: it owns the engine and its clock.
pub struct Host {
    engine: Engine,
    linker: Linker<State>,
    http: Http,
    storage: Arc<Storage>,
}

/// What became of one file of the plugins folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStatus {
    pub file: String,
    pub id: Option<String>,
    pub provider: Option<String>,
    pub error: Option<String>,
    pub update: Option<UpdateSource>,
}

impl Host {
    pub fn new(http: &Http) -> wasmtime::Result<Self> {
        let mut config = wasmtime::Config::new();
        #[cfg(target_os = "ios")]
        config.target("pulley64")?.signals_based_traps(false);
        config.epoch_interruption(true);
        let engine = Engine::new(&config)?;
        let mut linker = Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        bindings::Provider::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)?;
        v0_5::Provider::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)?;
        let weak = engine.weak();
        std::thread::Builder::new().name("plugin-clock".into()).spawn(move || {
            while let Some(engine) = weak.upgrade() {
                engine.increment_epoch();
                drop(engine);
                std::thread::sleep(EPOCH);
            }
        })?;
        Ok(Host { engine, linker, http: http.clone(), storage: Arc::new(Storage::new(None)) })
    }

    /// Keeps what plugins store with `persist` in `dir`, one file per plugin; otherwise it lasts until the host is dropped.
    pub fn with_data_dir(mut self, dir: PathBuf) -> Self {
        self.storage = Arc::new(Storage::new(Some(dir)));
        self
    }

    /// Adds every `*.wasm` of `dir` to `providers`. A plugin that fails is reported, not fatal.
    pub async fn load_dir(&self, dir: &Path, providers: &mut Providers) -> Vec<PluginStatus> {
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut files: Vec<_> = entries.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "wasm")).collect();
        files.sort();
        let mut out = Vec::new();
        for path in files {
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let mut update = None;
            let added = match self.load_with_update(&path).await {
                Ok((provider, source)) => {
                    update = source;
                    let info = provider.info();
                    let named = (info.id.clone(), info.name.clone());
                    providers.add(provider).map(|()| named)
                }
                Err(e) => Err(e),
            };
            if let Err(e) = &added {
                log::warn!("plugin {file}: {e}");
            }
            let (id, provider, error) = match added {
                Ok((id, name)) => (Some(id), Some(name), None),
                Err(e) => (None, None, Some(e)),
            };
            let update = update.filter(|_| id.is_some() && path.file_name().unwrap_or_default().to_str().is_some());
            out.push(PluginStatus { file, id, provider, error, update });
        }
        out
    }

    pub async fn load(&self, path: &Path) -> std::result::Result<Arc<dyn Provider>, String> {
        self.load_with_update(path).await.map(|(provider, _)| provider)
    }

    async fn load_with_update(&self, path: &Path) -> std::result::Result<(Arc<dyn Provider>, Option<UpdateSource>), String> {
        let bytes = tokio::fs::read(path).await.map_err(|e| e.to_string())?;
        let provider = self.load_bytes(path, &bytes).await?;
        Ok((provider, UpdateSource::parse(&bytes)))
    }

    pub async fn load_bytes(&self, path: &Path, bytes: &[u8]) -> std::result::Result<Arc<dyn Provider>, String> {
        let component = Component::new(&self.engine, bytes).map_err(|e| format!("{e:#}"))?;
        let pre = self.linker.instantiate_pre(&component).map_err(|e| format!("{e:#}"))?;
        let exported = |name: &str| pre.component().get_export_index(None, name).is_some();
        let exports = if exported("filter") || exported("license") {
            Exports::V0_5(v0_5::ProviderIndices::new(&pre).map_err(|e| format!("{e:#}"))?)
        } else {
            Exports::Current {
                core: bindings::ProviderIndices::new(&pre).map_err(|e| format!("{e:#}"))?,
                filter: if exported(FILTER) { Some(wit_filter::GuestIndices::new(&pre).map_err(|e| format!("{e:#}"))?) } else { None },
                license: if exported(LICENSE) { Some(wit_license::GuestIndices::new(&pre).map_err(|e| format!("{e:#}"))?) } else { None },
                progressive: if exported(PROGRESSIVE) { Some(wit_progressive::GuestIndices::new(&pre).map_err(|e| format!("{e:#}"))?) } else { None },
                sharing: if exported(SHARING) { Some(wit_sharing::GuestIndices::new(&pre).map_err(|e| format!("{e:#}"))?) } else { None },
            }
        };
        let runner = Runner { pre, exports, engine: self.engine.clone(), http: self.http.clone(), storage: self.storage.clone() };
        let file = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let call = async {
            let (mut store, guest) = runner.instance(&file, None).await?;
            guest.call_describe(&mut store).await
        };
        let info = finish(DESCRIBE_TIMEOUT, call, |info| Ok(Ok(info))).await.map_err(|e| e.to_string())?;
        Ok(Arc::new(WasmProvider { info: convert::info(info)?, runner }))
    }
}

/// Copies the plugin at `from` into `dir` under its own file name, replacing the one of that name. Returns that name.
pub fn install(from: &Path, dir: &Path) -> std::io::Result<String> {
    let file = from.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| n.ends_with(".wasm")).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a .wasm file"))?;
    std::fs::create_dir_all(dir)?;
    let part = dir.join(format!("{file}.part"));
    std::fs::copy(from, &part)?;
    std::fs::rename(&part, dir.join(&file)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    Ok(file)
}

/// Deletes the plugin `file` of `dir`: a bare `*.wasm` name, never a path.
pub fn uninstall(dir: &Path, file: &str) -> std::io::Result<()> {
    if Path::new(file).file_name().is_none_or(|n| n != file) || !file.ends_with(".wasm") {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("not a plugin: {file}")));
    }
    std::fs::remove_file(dir.join(file))
}

const NO_FILTER: &str = "the plugin has no filter interface";
const NO_LICENSE: &str = "the plugin has no license interface";
const FILTER: &str = "nightglass:provider/filter@0.6.2";
const LICENSE: &str = "nightglass:provider/license@0.6.2";
const PROGRESSIVE: &str = "nightglass:provider/progressive@0.6.2";
const SHARING: &str = "nightglass:provider/sharing@0.6.2";

/// Where a plugin's exports are, by the contract it was built for. A 0.5.0 plugin exports `filter` and `license` from
/// its world, which no later one does.
enum Exports {
    Current { core: bindings::ProviderIndices, filter: Option<wit_filter::GuestIndices>, license: Option<wit_license::GuestIndices>, progressive: Option<wit_progressive::GuestIndices>, sharing: Option<wit_sharing::GuestIndices> },
    V0_5(v0_5::ProviderIndices),
}

impl Exports {
    fn has_filter(&self) -> bool {
        matches!(self, Exports::Current { filter: Some(_), .. } | Exports::V0_5(_))
    }

    fn has_license(&self) -> bool {
        matches!(self, Exports::Current { license: Some(_), .. } | Exports::V0_5(_))
    }

    fn has_sharing(&self) -> bool {
        matches!(self, Exports::Current { sharing: Some(_), .. })
    }
}

/// One instance of a plugin.
enum Guest {
    Current { core: bindings::Provider, filter: Option<wit_filter::Guest>, license: Option<wit_license::Guest>, progressive: Option<wit_progressive::Guest>, sharing: Option<wit_sharing::Guest> },
    V0_5(v0_5::Provider),
}

type Answer<T> = wasmtime::Result<std::result::Result<T, wit::Error>>;

macro_rules! core_calls {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $out:ty;)*) => {
        impl Guest {
            $(async fn $name(&self, store: &mut Store<State>, $($arg: $ty),*) -> wasmtime::Result<$out> {
                match self {
                    Guest::Current { core, .. } => core.$name(store, $($arg),*).await,
                    Guest::V0_5(old) => old.$name(store, $($arg),*).await,
                }
            })*
        }
    };
}

core_calls! {
    call_describe() -> wit::ProviderInfo;
    call_load_catalog(config: &wit::Config) -> std::result::Result<wit::Catalog, wit::Error>;
    call_stream_url(config: &wit::Config, channel: &wit::Channel) -> std::result::Result<wit::Playback, wit::Error>;
    call_catchup_url(config: &wit::Config, channel: &wit::Channel, start: i64, end: i64) -> std::result::Result<wit::Playback, wit::Error>;
    call_episodes(config: &wit::Config, series: &wit::Series) -> std::result::Result<Vec<wit::Episode>, wit::Error>;
    call_movie_url(config: &wit::Config, movie: &wit::Movie) -> std::result::Result<wit::Playback, wit::Error>;
    call_episode_url(config: &wit::Config, series: &wit::Series, episode: &wit::Episode) -> std::result::Result<wit::Playback, wit::Error>;
}

impl Guest {
    async fn call_filter(&self, store: &mut Store<State>, config: &wit::Config, url: &str, media: &wit::Media) -> Answer<wit::Media> {
        match self {
            Guest::Current { filter: Some(filter), .. } => filter.call_filter(store, config, url, media).await,
            Guest::Current { filter: None, .. } => Err(wasmtime::Error::msg(NO_FILTER)),
            Guest::V0_5(old) => old.call_filter(store, config, url, media).await,
        }
    }

    async fn call_license(&self, store: &mut Store<State>, config: &wit::Config, request: &wit::LicenseRequest) -> Answer<Vec<u8>> {
        match self {
            Guest::Current { license: Some(license), .. } => license.call_license(store, config, request).await,
            Guest::Current { license: None, .. } => Err(wasmtime::Error::msg(NO_LICENSE)),
            Guest::V0_5(old) => old.call_license(store, config, request).await,
        }
    }

    /// True without the sharing interface.
    async fn call_shareable(&self, store: &mut Store<State>, config: &wit::Config, channel: &wit::Channel) -> wasmtime::Result<bool> {
        match self {
            Guest::Current { sharing: Some(sharing), .. } => sharing.call_shareable(store, config, channel).await,
            _ => Ok(true),
        }
    }
}

struct Runner {
    pre: wasmtime::component::InstancePre<State>,
    exports: Exports,
    engine: Engine,
    http: Http,
    storage: Arc<Storage>,
}

impl Runner {
    async fn instance(&self, plugin: &str, keys: Option<&str>) -> wasmtime::Result<(Store<State>, Guest)> {
        let mut wasi = WasiCtxBuilder::new();
        wasi.allow_tcp(false).allow_udp(false).allow_ip_name_lookup(false);
        let state = State {
            wasi: wasi.build(),
            table: ResourceTable::new(),
            limits: StoreLimitsBuilder::new().memory_size(MEMORY).memories(8).tables(64).table_elements(1 << 20).instances(64).build(),
            http: self.http.clone(),
            storage: self.storage.clone(),
            plugin: plugin.into(),
            keys: keys.map(str::to_string),
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|state| &mut state.limits);
        store.epoch_deadline_async_yield_and_update(1);
        let instance = self.pre.instantiate_async(&mut store).await?;
        let guest = match &self.exports {
            Exports::Current { core, filter, license, progressive, sharing } => Guest::Current {
                core: core.load(&mut store, &instance)?,
                filter: filter.as_ref().map(|f| f.load(&mut store, &instance)).transpose()?,
                license: license.as_ref().map(|l| l.load(&mut store, &instance)).transpose()?,
                progressive: progressive.as_ref().map(|p| p.load(&mut store, &instance)).transpose()?,
                sharing: sharing.as_ref().map(|s| s.load(&mut store, &instance)).transpose()?,
            },
            Exports::V0_5(old) => Guest::V0_5(old.load(&mut store, &instance)?),
        };
        Ok((store, guest))
    }
}

/// Waits for a guest call, instantiation included, at most `limit`: guest code yields at every clock
/// tick, so even a plugin stuck in a loop is dropped.
async fn finish<R, T>(limit: Duration, call: impl Future<Output = wasmtime::Result<R>>, map: impl FnOnce(R) -> Result<std::result::Result<T, wit::Error>>) -> Result<T> {
    let returned = tokio::time::timeout(limit, call)
        .await
        .map_err(|_| IptvError::Plugin("took too long".into()))?
        .map_err(plugin_failed)?;
    map(returned)?.map_err(convert::from_wit_error)
}

fn plugin_failed(e: wasmtime::Error) -> IptvError {
    IptvError::Plugin(format!("{e:#}"))
}

struct CatalogBudget(usize);

impl std::io::Write for CatalogBudget {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.checked_sub(buf.len()).ok_or_else(|| std::io::Error::other("catalogue too large"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl CatalogBudget {
    fn include(&mut self, value: &impl Serialize) -> Result<()> {
        serde_json::to_writer(self, value).map_err(|e| IptvError::Plugin(e.to_string()))
    }
}

struct WasmProvider {
    info: ProviderInfo,
    runner: Runner,
}

impl WasmProvider {
    async fn call<R, T>(&self, run: impl AsyncFnOnce(&mut Store<State>, Guest) -> wasmtime::Result<std::result::Result<R, wit::Error>>, map: impl FnOnce(R) -> Result<T>) -> Result<T> {
        self.call_within(CALL_TIMEOUT, run, map).await
    }

    async fn call_within<R, T>(
        &self,
        limit: Duration,
        run: impl AsyncFnOnce(&mut Store<State>, Guest) -> wasmtime::Result<std::result::Result<R, wit::Error>>,
        map: impl FnOnce(R) -> Result<T>,
    ) -> Result<T> {
        let call = async {
            let (mut store, guest) = self.runner.instance(&self.info.id, Some(&self.info.id)).await?;
            run(&mut store, guest).await
        };
        map(finish(limit, call, Ok).await?)
    }
}

impl Provider for WasmProvider {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn catalog<'a>(&'a self, config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async move {
            self.call(async |store, guest| guest.call_load_catalog(store, &convert::config(config)).await, |c| Ok(convert::catalog(c, self.info.resolves_streams))).await
        })
    }

    fn catalog_with_progress<'a>(&'a self, config: &'a Config, report: &'a (dyn Fn(CatalogProgress) + Sync)) -> BoxFuture<'a, Result<Catalog>> {
        if !matches!(self.runner.exports, Exports::Current { progressive: Some(_), .. }) {
            return self.catalog(config);
        }
        Box::pin(async move {
            let config = convert::config(config);
            let resolves = self.info.resolves_streams;
            let (live, services) = self.call(async |store, guest| {
                let Guest::Current { progressive: Some(api), .. } = guest else { unreachable!() };
                api.call_load_live(store, &config).await
            }, Ok).await?;
            let total = services.len();
            if total > 32 || services.iter().any(|name| name.trim().is_empty() || name.len() > 128) {
                return Err(IptvError::Plugin("invalid catalogue batch list".into()));
            }
            let mut catalog = convert::catalog(live, resolves);
            let mut budget = CatalogBudget(64 << 20);
            budget.include(&catalog)?;
            for (completed, service) in services.into_iter().enumerate() {
                report(CatalogProgress {
                    live: (completed == 0).then(|| catalog.clone()),
                    service, completed, total, movies: catalog.movies.len(), series: catalog.series.len(),
                });
                let (movies, series) = self.call(async |store, guest| {
                    let Guest::Current { progressive: Some(api), .. } = guest else { unreachable!() };
                    api.call_load_batch(store, &config, completed as u32).await
                }, Ok).await?;
                let movies: Vec<_> = movies.into_iter().filter_map(|m| convert::movie(m, resolves)).collect();
                let series: Vec<_> = series.into_iter().map(convert::series).collect();
                budget.include(&(&movies, &series))?;
                catalog.movies.extend(movies);
                catalog.series.extend(series);
            }
            Ok(catalog)
        })
    }

    fn stream_url<'a>(&'a self, config: &'a Config, channel: &'a Channel) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move {
            if !self.info.resolves_streams {
                return Ok(channel.stream.clone().into());
            }
            self.call(async |store, guest| guest.call_stream_url(store, &convert::config(config), &convert::to_wit_channel(channel)).await, convert::playback).await
        })
    }

    fn catchup_url<'a>(&'a self, config: &'a Config, channel: &'a Channel, start: i64, end: i64) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move {
            self.call(async |store, guest| guest.call_catchup_url(store, &convert::config(config), &convert::to_wit_channel(channel), start, end).await, convert::playback).await
        })
    }

    fn episodes<'a>(&'a self, config: &'a Config, series: &'a Series) -> BoxFuture<'a, Result<Vec<Episode>>> {
        Box::pin(async move {
            self.call(async |store, guest| guest.call_episodes(store, &convert::config(config), &convert::to_wit_series(series)).await, |e| Ok(e.into_iter().filter_map(|e| convert::episode(e, self.info.resolves_streams)).collect())).await
        })
    }

    fn movie_url<'a>(&'a self, config: &'a Config, movie: &'a Movie) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move {
            if !self.info.resolves_streams {
                return Playback::stored(&movie.stream);
            }
            self.call(async |store, guest| guest.call_movie_url(store, &convert::config(config), &convert::to_wit_movie(movie)).await, convert::playback).await
        })
    }

    fn episode_url<'a>(&'a self, config: &'a Config, series: &'a Series, episode: &'a Episode) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move {
            if !self.info.resolves_streams {
                return Playback::stored(&episode.stream);
            }
            let (series, episode) = (convert::to_wit_series(series), convert::to_wit_episode(episode));
            self.call(async |store, guest| guest.call_episode_url(store, &convert::config(config), &series, &episode).await, convert::playback).await
        })
    }

    fn filter<'a>(&'a self, config: &'a Config, url: &'a Url, media: Media) -> BoxFuture<'a, Result<Media>> {
        Box::pin(async move {
            if !self.runner.exports.has_filter() {
                return Err(IptvError::Plugin(NO_FILTER.into()));
            }
            let media = convert::to_wit_media(media);
            self.call_within(FILTER_TIMEOUT, async |store, guest| guest.call_filter(store, &convert::config(config), url.as_str(), &media).await, |m| Ok(convert::media(m))).await
        })
    }

    fn license<'a>(&'a self, config: &'a Config, request: &'a LicenseRequest) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            if !self.runner.exports.has_license() {
                return Err(IptvError::Plugin(NO_LICENSE.into()));
            }
            let request = convert::to_wit_license_request(request);
            self.call_within(LICENSE_TIMEOUT, async |store, guest| guest.call_license(store, &convert::config(config), &request).await, Ok).await
        })
    }

    fn shareable<'a>(&'a self, config: &'a Config, channel: &'a Channel) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            if !self.runner.exports.has_sharing() {
                return true;
            }
            let channel = convert::to_wit_channel(channel);
            let asked = self.call_within(SHARING_TIMEOUT, async |store, guest| guest.call_shareable(store, &convert::config(config), &channel).await.map(Ok), Ok).await;
            asked.unwrap_or_else(|e| {
                log::warn!("plugin {}: sharing: {e}", self.info.id);
                false
            })
        })
    }
}

#[test]
fn catalogue_budget_is_shared_across_batches() {
    let mut budget = CatalogBudget(10);
    budget.include(&["abc"]).unwrap();
    budget.include(&[0]).unwrap();
    assert!(budget.include(&[1]).is_err());
}
