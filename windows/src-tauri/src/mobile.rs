use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::io::{Read, Write};
#[cfg(target_os = "android")]
use std::path::Path;

use nightglass_core::{Config, Drm, Http, Manifest, Provider, RelayServer};
use serde_json::{Value, json};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Emitter, Manager, State, Wry};
#[cfg(target_os = "android")]
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

/// Called before Tauri starts, so every HTTPS client can use the Android trust store.
#[cfg(target_os = "android")]
#[jni::jni_mangle("dev.marcdown.nightglass.MainActivity")]
pub fn init_tls<'a>(
    mut env: jni::EnvUnowned<'a>,
    _activity: jni::objects::JObject<'a>,
    context: jni::objects::JObject<'a>,
) {
    // On older TV kernels without getrandom(), AWS-LC can wait indefinitely for the
    // kernel entropy counter. Use ring's system RNG, as for Android source storage.
    let _ = rustls::crypto::ring::default_provider().install_default();
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

/// Android supplies the CDM. Only the provider's license exchange needs the app.
pub struct Widevine(pub RelayServer);

#[derive(serde::Serialize, serde::Deserialize)]
pub struct NativeDrm {
    manifest: Manifest,
    license: url::Url,
}

impl Widevine {
    pub async fn prepare(&self, provider: std::sync::Arc<dyn Provider>, config: Config, url: url::Url, drm: Drm) -> nightglass_core::Result<NativeDrm> {
        let license = self.0.license_url(provider, config, url, drm.context).await?;
        Ok(NativeDrm { manifest: drm.manifest, license })
    }
}

pub struct Player(PluginHandle<Wry>, std::sync::Mutex<Vec<url::Url>>);

#[cfg(target_os = "android")]
pub fn multicast(app: &tauri::AppHandle, enable: bool) -> Result<(), String> {
    app.state::<Player>().call("command", json!({"args":[if enable { "discover" } else { "undiscover" }]}))
}

#[cfg(target_os = "android")]
#[tauri::command(async)]
pub fn android_migration(player: State<'_, Player>, operation: String, prefs: Option<String>) -> Result<Value, String> {
    player.0.run_mobile_plugin::<Value>("migration", json!({ "operation": operation, "prefs": prefs.unwrap_or_default() })).map_err(|e| e.to_string())
}

impl Player {
    pub fn support_email(&self) -> Result<(), String> {
        self.call("openSupport", json!({ "url": crate::SUPPORT_DRAFT }))
    }

    pub async fn stop_for_move(&self, relay: &RelayServer) -> Result<(), String> {
        let tracks = nightglass_core::lock(&self.1).clone();
        self.call("command", json!({"args":["release"]}))?;
        for url in tracks {
            if !relay.retire(url.as_str()).await {
                return Err("Playback still active".into());
            }
        }
        Ok(())
    }

    fn call(&self, command: &str, payload: Value) -> Result<(), String> {
        self.0.run_mobile_plugin::<Value>(command, payload).map(|_| ()).map_err(|e| e.to_string())
    }

    #[cfg(target_os = "android")]
    pub fn access(&self, operation: &str) -> Result<Value, String> {
        self.0.run_mobile_plugin::<Value>("playbackAccess", json!({ "operation": operation })).map_err(|e| e.to_string())
    }

    #[cfg(target_os = "android")]
    pub fn set_access(&self, allowed: bool) -> Result<(), String> {
        self.call("setAccess", json!({ "allowed": allowed }))
    }

    #[cfg(target_os = "ios")]
    pub fn stop(&self) -> Result<(), String> {
        self.call("command", json!({ "args": ["stop"] }))
    }

    #[cfg(target_os = "android")]
    /// The architecture of the release APK to offer, when this copy was sideloaded rather than installed by a store.
    pub fn update_source(&self) -> Result<Option<String>, String> {
        let r = self.0.run_mobile_plugin::<Value>("updateSource", json!({})).map_err(|e| e.to_string())?;
        Ok(r["manual"].as_bool().unwrap_or(false).then(|| r["abi"].as_str().map(str::to_owned)).flatten())
    }

    #[cfg(target_os = "android")]
    pub fn install_apk(&self, path: &std::path::Path) -> Result<(), String> {
        self.call("installApk", json!({ "path": path }))
    }

    #[cfg(target_os = "android")]
    pub fn plugin_inbox(&self) -> Result<Value, String> {
        self.0
            .run_mobile_plugin::<Value>("pluginInbox", json!({}))
            .map_err(|e| e.to_string())
    }

    #[cfg(target_os = "android")]
    fn settings_path(&self, path: &str) -> Result<FilePath, String> {
        const INVALID: &str = "Invalid settings file location.";
        if let Ok(uri) = url::Url::parse(path) {
            return if uri.scheme() == "content" && uri.has_host() {
                Ok(FilePath::Url(uri))
            } else {
                Err(INVALID.into())
            };
        }
        let inbox = self.plugin_inbox()?;
        let dir = Path::new(inbox["dir"].as_str().ok_or(INVALID)?);
        let known = ["nightglass-settings.json", "nightglass-connection-report.txt"].map(|name| dir.join(name));
        let file = known.into_iter().find(|file| file.as_os_str() == path).ok_or(INVALID)?;
        if !dir.is_absolute() || file.is_symlink() {
            return Err(INVALID.into());
        }
        Ok(FilePath::Path(file))
    }

    #[cfg(target_os = "android")]
    pub fn settings_export(&self, app: &tauri::AppHandle, path: &str, bytes: &[u8]) -> Result<(), String> {
        match self.settings_path(path)? {
            FilePath::Path(_) => crate::settings::write_file(path, bytes),
            FilePath::Url(uri) => {
                let mut options = OpenOptions::new();
                options.read(false).write(true).truncate(true);
                app.fs().open(FilePath::Url(uri), options).and_then(|mut file| file.write_all(bytes))
            }
        }
        .map_err(|_| "Cannot write the settings file.".into())
    }

    #[cfg(target_os = "android")]
    pub fn settings_import(&self, app: &tauri::AppHandle, path: &str, limit: usize) -> Result<Vec<u8>, String> {
        const ERROR: &str = "Cannot read the settings file.";
        let mut options = OpenOptions::new();
        options.read(true);
        let file = app.fs().open(self.settings_path(path)?, options).map_err(|_| ERROR)?;
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| ERROR)?;
        Ok(bytes)
    }

    #[cfg(target_os = "android")]
    pub fn document_name(&self, uri: &url::Url) -> Result<String, String> {
        let r = self
            .0
            .run_mobile_plugin::<Value>("documentName", json!({ "url": uri }))
            .map_err(|e| e.to_string())?;
        r["name"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "Missing document name".into())
    }

    /// To the picture shown at `ms` on the broadcaster's clock.
    pub fn seek_absolute(&self, ms: i64) -> Result<(), String> {
        self.call("seekAbsolute", json!({ "ms": ms }))
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        self.call("speed", json!({ "speed": speed }))
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.call("set", json!({ "name": name, "value": value }))
    }
}

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_nightglass_player);

/// The status a video was refused with: `Response code: 403` from Media3, `HTTP 403` from Player.swift.
fn refused(event: &Value) -> Option<u16> {
    let error = event["error"].as_str()?;
    ["Response code: ", "HTTP "].iter().find_map(|before| error.split_once(before)?.1.get(..3)?.parse().ok())
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("player")
        .setup(|app, api| {
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_nightglass_player)?;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin("dev.marcdown.nightglass", "PlayerPlugin")?;
            let emitter = app.clone();
            let events: Channel<Value> = Channel::new(move |body| {
                if let InvokeResponseBody::Json(json) = body
                    && let Ok(payload) = serde_json::from_str::<Value>(&json)
                {
                    if payload["event"] == "connection" {
                        let url = payload["url"].as_str().and_then(|url| emitter.try_state::<nightglass_core::RelayServer>()?.origin(url));
                        if let Some((url, http)) = url.zip(emitter.try_state::<Http>()) {
                            let number = |name: &str| payload[name].as_u64().unwrap_or(0);
                            http.video_connection(&url, payload["outcome"].as_str().unwrap_or("failed"), number("ms"), number("bytes"));
                        }
                        return Ok(());
                    }
                    let (ended, opened) = (payload["event"] == "end-file", payload["event"] == "playback-restart");
                    let url = || emitter.try_state::<nightglass_core::RelayServer>()?.origin(&emitter.try_state::<crate::Opened>()?.get(nightglass_sync::MAIN)?);
                    if (ended || opened)
                        && let Some((url, http)) = url().zip(emitter.try_state::<Http>())
                    {
                        if ended {
                            http.ended(nightglass_sync::MAIN, |told| *told == url);
                        }
                        match refused(&payload) {
                            Some(status) => http.video_refused(&url, status),
                            None if opened => http.video_opened(&url),
                            None => {}
                        }
                    }
                    let _ = emitter.emit("mpv", payload);
                }
                Ok(())
            });
            handle.run_mobile_plugin::<Value>("setEvents", json!({ "channel": events }))?;
            app.manage(Player(handle, std::sync::Mutex::default()));
            Ok(())
        })
        .build()
}

#[expect(clippy::too_many_arguments, reason = "each command passes its own few")]
#[tauri::command]
pub async fn mpv_play(player: State<'_, Player>, http: State<'_, Http>, relay: State<'_, nightglass_core::RelayServer>, opened: State<'_, crate::Opened>, url: String, headers: HashMap<String, String>, options: Option<String>, drm: Option<NativeDrm>, tracks: Option<Vec<nightglass_core::Track>>) -> Result<(), String> {
    #[cfg(target_os = "ios")]
    crate::access::require_playback()?;
    let origin = relay.origin(&url);
    let stop = async {
        if let Err(e) = player.call("command", json!({ "args": ["stop"] })) {
            log::warn!("player: stopping before the next stream: {e}");
        }
    };
    let Some(opening) = http.plays_in(nightglass_sync::MAIN, origin.clone(), stop).await else { return Ok(()) };
    opened.set(nightglass_sync::MAIN, &url);
    let tracks = tracks.unwrap_or_default();
    *nightglass_core::lock(&player.1) = tracks.iter().map(|track| track.url.clone()).collect();
    let played = player.call("play", json!({
        "url": url, "headers": headers, "options": options.unwrap_or_default(), "tracks": tracks,
        "licenseUrl": drm.as_ref().map(|d| &d.license),
        "manifest": drm.as_ref().map(|d| d.manifest),
    }));
    if played.is_err() {
        http.ended(nightglass_sync::MAIN, |told| Some(told) == origin.as_ref());
    } else if !opening.wanted() {
        player.call("command", json!({ "args": ["stop"] }))?;
    }
    played
}

#[tauri::command]
pub async fn mpv_command(player: State<'_, Player>, http: State<'_, Http>, args: Vec<String>) -> Result<(), String> {
    if args.first().is_some_and(|arg| arg == "stop") {
        http.stopped(nightglass_sync::MAIN);
    }
    player.call("command", json!({ "args": args }))
}

#[tauri::command(async)]
pub fn mpv_set(player: State<'_, Player>, name: String, value: String) -> Result<(), String> {
    player.set(&name, &value)
}

/// Live HLS: to the picture shown at `ms` (milliseconds since the epoch) on the broadcaster's clock.
#[tauri::command(async)]
pub fn mpv_seek_absolute(player: State<'_, Player>, ms: i64) -> Result<(), String> {
    player.seek_absolute(ms)
}

#[tauri::command(async)]
pub fn mpv_speed(player: State<'_, Player>, speed: f64) -> Result<(), String> {
    player.set_speed(speed)
}

/// Where the video goes in the window: x, y, width, height in physical pixels.
#[tauri::command(async)]
pub fn video_place(player: State<'_, Player>, rect: [i32; 4]) {
    let _ = player.call("place", json!({ "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3] }));
}

#[tauri::command(async)]
pub fn open_url(player: State<'_, Player>, url: String) -> Result<(), String> {
    player.call("openUrl", json!({ "url": url }))
}

/// What the page lays itself out for: `tv` (a remote) or a touch screen, and the `insets` of the system bars.
#[tauri::command(async)]
pub fn device(player: State<'_, Player>) -> Result<Value, String> {
    player.0.run_mobile_plugin::<Value>("device", json!({})).map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
#[tauri::command(async)]
pub fn android_exit(player: State<'_, Player>) -> Result<(), String> {
    player.call("exitApp", json!({}))
}

/// The phone's full-screen player: system bars hidden and, with `landscape`, the screen turned.
#[tauri::command(async)]
pub fn immersive(player: State<'_, Player>, on: bool, landscape: bool) -> Result<(), String> {
    player.call("immersive", json!({ "on": on, "landscape": landscape }))
}

/// The reminders the phone shows by itself, in place of the ones it had: it suspends the page behind other apps.
#[tauri::command(async)]
pub fn hold_reminders(player: State<'_, Player>, reminders: Value) -> Result<(), String> {
    player.call("holdReminders", json!({ "reminders": reminders }))
}

/// The system's keyboard, for the text field holding the focus.
#[tauri::command(async)]
pub fn show_keyboard(player: State<'_, Player>) -> Result<(), String> {
    player.call("showKeyboard", json!({}))
}

#[tauri::command]
pub async fn pip_open() -> Result<(), String> {
    Err("Picture in picture is not available on this device.".into())
}

#[tauri::command]
pub async fn pip_close() -> Result<(), String> {
    Ok(())
}
