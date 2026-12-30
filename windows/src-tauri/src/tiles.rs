//! Multi-view: up to four extra mpv instances, each drawing into its own child window placed where
//! the page leaves a hole for it. The main player's window is hidden meanwhile.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use nightglass_core::{Http, RelayServer};
use tauri::{AppHandle, Manager, State};

use crate::mpv::{self, Mpv};
use crate::{MainWindow, VideoHost};

pub const MAX: usize = 4;

struct Tile {
    mpv: Arc<Mpv>,
    host: isize,
}

#[derive(Default)]
pub struct Tiles(Mutex<HashMap<usize, Tile>>);

impl Tiles {
    /// Tile `index`'s player, while it has one.
    pub fn mpv(&self, index: usize) -> Option<Arc<Mpv>> {
        self.0.lock().ok()?.get(&index).map(|t| t.mpv.clone())
    }
}

/// Where libmpv is (libmpv-2.dll, @rpath/libmpv.dylib, libmpv.so.2), for the tiles' instances.
pub struct MpvDll(pub PathBuf);

/// What a tile plays: the stream, the headers it wants, and per-file mpv options such as `sid=no`.
#[derive(serde::Deserialize)]
pub struct TileLoad {
    url: String,
    headers: HashMap<String, String>,
    options: String,
    volume: f64,
}

/// Whether tile `index` can open `url` now that its account had time to see what stopped. False when the tile was given
/// something else meanwhile.
#[tauri::command]
pub async fn tile_opens(app: AppHandle, http: State<'_, Http>, relay: State<'_, RelayServer>, index: usize, url: String) -> Result<bool, String> {
    let stop = async move {
        let stopped = tauri::async_runtime::spawn_blocking(move || {
            let mpv = app.state::<Tiles>().0.lock().ok()?.get(&index)?.mpv.clone();
            Some(mpv.stop_within(20))
        });
        if let Ok(Some(Err(e))) = stopped.await {
            log::warn!("tile {index}: stopping before the next stream: {e}");
        }
    };
    Ok(http.plays_in(&nightglass_sync::tile(index), relay.origin(&url), stop).await.is_some())
}

/// Tile `index` is about to close: a `tile_opens` on its way gives up at once.
#[tauri::command]
pub fn tile_leaves(http: State<'_, Http>, index: usize) {
    http.stopped(&nightglass_sync::tile(index));
}

/// Plays `load` in tile `index`, made on first use, at `rect` (x, y, width, height in physical pixels).
// Windows: on the main thread, which owns the tiles' windows. macOS and Linux: off it, where mpv's video output
// (macOS) or the GL drawing (Linux) waits on it.
#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn tile_play(
    app: AppHandle,
    tiles: State<'_, Tiles>,
    index: usize,
    load: TileLoad,
    rect: [i32; 4],
    muted: bool,
) -> Result<(), String> {
    let (http, origin) = (app.state::<Http>(), app.state::<RelayServer>().origin(&load.url));
    let played = play(&app, &tiles, index, load, rect, muted);
    if played.is_err() {
        http.ended(&nightglass_sync::tile(index), |told| Some(told) == origin.as_ref());
    }
    played
}

fn play(app: &AppHandle, tiles: &Tiles, index: usize, load: TileLoad, rect: [i32; 4], muted: bool) -> Result<(), String> {
    let TileLoad { url, headers, options, volume } = load;
    if index >= MAX {
        return Err(format!("Tile {index} out of range"));
    }
    let mut tiles = tiles.0.lock().map_err(|e| e.to_string())?;
    let tile = match tiles.entry(index) {
        Entry::Occupied(e) => e.into_mut(),
        Entry::Vacant(slot) => {
            let host = mpv::tile_host(app.state::<MainWindow>().0, rect);
            let instance = match Mpv::new(&app.state::<MpvDll>().0, host) {
                Ok(instance) => Arc::new(instance),
                Err(e) => {
                    mpv::destroy_host(host);
                    return Err(e);
                }
            };
            // Four streams at once: a small back buffer each.
            instance.set("demuxer-max-back-bytes", "16MiB")?;
            let (pump, handle) = (instance.clone(), app.clone());
            std::thread::spawn(move || pump.pump(&handle, "tile", Some(index)));
            slot.insert(Tile { mpv: instance, host })
        }
    };
    mpv::move_host(tile.host, rect);
    tile.mpv.headers(&headers)?;
    tile.mpv.set_clock(app.state::<RelayServer>().new_load(&url));
    app.state::<crate::Opened>().set(&nightglass_sync::tile(index), &url);
    tile.mpv.set("volume", &volume.to_string())?;
    tile.mpv.set("mute", if muted { "yes" } else { "no" })?;
    let options = mpv::with_decoded_options(&url, &options, true);
    if options.is_empty() {
        tile.mpv.command(&["loadfile", &url, "replace"])
    } else {
        tile.mpv.command(&["loadfile", &url, "replace", "-1", &options]).or_else(|_| tile.mpv.command(&["loadfile", &url, "replace", &options]))
    }
}

#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn tile_rect(tiles: State<'_, Tiles>, index: usize, rect: [i32; 4]) -> Result<(), String> {
    if let Some(tile) = tiles.0.lock().map_err(|e| e.to_string())?.get(&index) {
        mpv::move_host(tile.host, rect);
    }
    Ok(())
}

/// Only one tile is heard at a time.
#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn tile_mute(tiles: State<'_, Tiles>, index: usize, muted: bool) -> Result<(), String> {
    if let Some(tile) = tiles.0.lock().map_err(|e| e.to_string())?.get(&index) {
        tile.mpv.set("mute", if muted { "yes" } else { "no" })?;
    }
    Ok(())
}

/// Sets one of a tile's mpv properties, such as its subtitle track.
#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn tile_set(tiles: State<'_, Tiles>, index: usize, name: String, value: String) -> Result<(), String> {
    if let Some(tile) = tiles.0.lock().map_err(|e| e.to_string())?.get(&index) {
        tile.mpv.set(&name, &value)?;
    }
    Ok(())
}

/// Stops a tile and frees its mpv instance and window; `None` closes them all.
#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn tile_close(tiles: State<'_, Tiles>, http: State<'_, Http>, index: Option<usize>) -> Result<(), String> {
    let mut tiles = tiles.0.lock().map_err(|e| e.to_string())?;
    let indexes: Vec<usize> = match index {
        Some(i) => vec![i],
        None => (0..MAX).collect(),
    };
    for i in indexes {
        if let Some(tile) = tiles.remove(&i) {
            // The pump thread sees the shutdown and drops its handle, which destroys the instance.
            let _ = tile.mpv.command(&["quit"]);
            mpv::destroy_host(tile.host);
        }
        http.stopped(&nightglass_sync::tile(i));
    }
    Ok(())
}

/// Multi-view on: the main player's window steps aside so the tiles show.
#[tauri::command]
pub fn tiles_mode(host: State<'_, VideoHost>, on: bool) {
    mpv::show_host(host.0, !on);
}
