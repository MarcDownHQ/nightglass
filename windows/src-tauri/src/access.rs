use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;
use tauri::AppHandle;

static ALLOWED: AtomicBool = AtomicBool::new(cfg!(any(not(paywall), test)));

/// Checked where playback starts, below the page. On Android the player itself checks.
#[cfg(not(target_os = "android"))]
pub fn require_playback() -> Result<(), String> {
    if ALLOWED.load(Ordering::Acquire) {
        return Ok(());
    }
    #[cfg(paywall)]
    paywall::prompt();
    Err("Unlock playback".into())
}

/// `None` in a build made without the paywall.
#[tauri::command]
pub async fn access(app: AppHandle, operation: String, value: Option<String>) -> Result<Option<Value>, String> {
    #[cfg(paywall)]
    return paywall::run(app, &operation, value.unwrap_or_default()).await.map(Some);
    #[cfg(not(paywall))]
    {
        let _ = (app, operation, value);
        Ok(None)
    }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "android")]
    if cfg!(not(paywall)) {
        use tauri::Manager;
        app.state::<crate::mobile::Player>().set_access(true)?;
    }
    #[cfg(paywall)]
    paywall::setup(app)?;
    let _ = app;
    Ok(())
}

#[cfg(paywall)]
mod paywall {
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use nightglass_core::lock;
    use serde_json::json;
    use tauri::{Emitter, Manager};

    use super::*;
    use crate::license::{Access, Api, Failure, License, device_hash};
    use crate::unix_now;

    static APP: OnceLock<AppHandle> = OnceLock::new();

    #[cfg(license_sandbox)]
    const SERVER: (&str, &str, &str) = ("https://nightglass-sandbox.marcdown.dev", "eZIiuoZ1WQqxtzIi3Ihl4kAQD8zu74OHV-djhy4lHqA", "access-sandbox.json");
    #[cfg(not(license_sandbox))]
    const SERVER: (&str, &str, &str) = ("https://nightglass.marcdown.dev", "cy0EAwFPGvihikz5rC1So0yQGrxyRolOoWz2PZv0Ok4", "access.json");

    /// The store this build is sold in, when there is one. It reports purchases made there.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Channel {
        Direct,
        #[cfg(target_os = "android")]
        Play,
        #[cfg(apple_store)]
        Apple,
    }

    impl Channel {
        fn name(self) -> &'static str {
            match self {
                Self::Direct => "direct",
                #[cfg(target_os = "android")]
                Self::Play => "play",
                #[cfg(apple_store)]
                Self::Apple => "apple",
            }
        }
    }

    #[derive(Clone)]
    struct Pairing {
        code: String,
        secret: String,
        expires: i64,
    }

    struct State {
        license: License,
        channel: Channel,
        store: Value,
        status: &'static str,
        busy: bool,
        pairing: Option<Pairing>,
        key: Option<String>,
        checked: i64,
        failures: u32,
    }

    struct Paywall {
        api: Api,
        state: Mutex<State>,
        wake: tokio::sync::Notify,
    }

    fn paywall(app: &AppHandle) -> &Paywall {
        app.state::<Paywall>().inner()
    }

    impl State {
        fn access(&self) -> Access {
            let own = self.license.access(unix_now());
            if own == Access::Owned || self.store["access"] == "owned" {
                return Access::Owned;
            }
            #[cfg(apple_store)]
            if self.channel == Channel::Apple {
                return match self.store["access"].as_str() {
                    Some("trial") if self.license.now(unix_now()) < self.store["ends"].as_i64().unwrap_or_default() / 1000 => Access::Trial,
                    Some("trial" | "expired") => Access::Expired,
                    _ => Access::Available,
                };
            }
            own
        }

        fn ends(&self) -> i64 {
            self.license.ends().map_or_else(|| self.store["ends"].as_i64().unwrap_or_default(), |ends| ends * 1000)
        }

        fn snapshot(&self) -> Value {
            let store = self.store["status"].as_str().filter(|_| self.status == "ready");
            json!({
                "channel": self.channel.name(),
                "access": self.access(),
                "ends": self.ends(),
                "price": if self.channel == Channel::Direct { json!("€4.99") } else { self.store["price"].clone() },
                "canTrial": self.store["canTrial"].as_bool().unwrap_or(true),
                "status": store.unwrap_or(self.status),
                "store": self.store["status"],
                "busy": self.busy || self.store["busy"] == true,
                "pairing": self.pairing.as_ref().map(|p| json!({ "code": p.code, "url": format!("{}/activate/#{}", SERVER.0, p.code), "expires": p.expires * 1000 })),
                "key": self.key,
                "site": SERVER.0.trim_start_matches("https://"),
            })
        }
    }

    #[cfg(not(target_os = "android"))]
    pub fn prompt() {
        if let Some(app) = APP.get() {
            let _ = app.emit_to("main", "access-locked", ());
        }
    }

    fn publish(app: &AppHandle) -> Value {
        let (state, allowed) = {
            let state = lock(&paywall(app).state);
            (state.snapshot(), matches!(state.access(), Access::Trial | Access::Owned))
        };
        let before = ALLOWED.swap(allowed, Ordering::AcqRel);
        #[cfg(target_os = "android")]
        if before != allowed
            && let Err(e) = app.state::<crate::mobile::Player>().set_access(allowed)
        {
            log::warn!("access: {e}");
        }
        #[cfg(not(target_os = "android"))]
        if before && !allowed {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || crate::stop_all(&app));
        }
        let _ = app.emit_to("main", "access", &state);
        state
    }

    fn update(app: &AppHandle, change: impl FnOnce(&mut State)) {
        change(&mut lock(&paywall(app).state));
        publish(app);
    }

    /// The device's own id where the system has one, else one kept with the licence.
    fn device(dir: &std::path::Path, known: Option<String>) -> String {
        if let Some(id) = known {
            return device_hash(&id);
        }
        let path = dir.join("device-id");
        let id = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            let id = uuid::Uuid::new_v4().to_string();
            let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, &id));
            id
        });
        device_hash(&id)
    }

    pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
        use base64::Engine;
        let dir = app.path().app_data_dir()?;
        let public = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(SERVER.1)?;
        #[cfg(target_os = "android")]
        let (channel, known, store) = {
            let info = app.state::<crate::mobile::Player>().access("identity")?;
            let channel = if info["play"] == true { Channel::Play } else { Channel::Direct };
            (channel, info["device"].as_str().map(str::to_owned), info)
        };
        #[cfg(desktop)]
        let (known, store) = (crate::license::machine_id(), Value::Null);
        #[cfg(target_os = "ios")]
        let (known, store) = (None, Value::Null);
        #[cfg(apple_store)]
        let channel = Channel::Apple;
        #[cfg(all(not(apple_store), not(target_os = "android")))]
        let channel = Channel::Direct;
        let license = License::load(dir.join(SERVER.2), device(&dir, known), public, unix_now());
        let state = State { license, channel, store, status: "ready", busy: false, pairing: None, key: None, checked: 0, failures: 0 };
        app.manage(Paywall { api: Api::new(SERVER.0), state: Mutex::new(state), wake: tokio::sync::Notify::new() });
        let _ = APP.set(app.clone());
        publish(app);
        #[cfg(apple_store)]
        apple::request("status")?;
        let app = app.clone();
        tauri::async_runtime::spawn(async move { watch(&app).await });
        Ok(())
    }

    async fn call(app: &AppHandle, path: &str, mut body: Value) -> Result<Value, Failure> {
        body["device"] = lock(&paywall(app).state).license.device().into();
        paywall(app).api.post(path, body).await
    }

    fn accept(app: &AppHandle, reply: &Value) -> bool {
        let mut accepted = false;
        update(app, |state| {
            accepted = reply["token"].as_str().is_some_and(|token| state.license.accept(token, unix_now()));
            state.status = if accepted { "ready" } else { "error" };
            if accepted {
                state.checked = state.license.now(unix_now());
                state.failures = 0;
            }
        });
        accepted
    }

    async fn refresh(app: &AppHandle) {
        let token = lock(&paywall(app).state).license.raw().map(str::to_owned);
        let Some(token) = token else { return correct(app).await };
        let reply = call(app, "refresh", json!({ "token": token })).await;
        if lock(&paywall(app).state).license.raw() != Some(&token) {
            return;
        }
        match reply {
            Ok(reply) if accept(app, &reply) => {
                if reply["revoked"] == true {
                    update(app, |state| state.status = "invalid");
                }
            }
            Err(Failure::Refused(403, reason)) if reason == "revoked" => update(app, |state| {
                state.license.clear();
                state.status = "invalid";
            }),
            _ => lock(&paywall(app).state).failures += 1,
        }
    }

    /// An App Store trial has no token to carry the server's time.
    async fn correct(app: &AppHandle) {
        let reply = paywall(app).api.post("time", json!({})).await;
        let at = reply.ok().and_then(|reply| reply["at"].as_i64());
        update(app, |state| match at {
            Some(at) => {
                state.license.correct(at, unix_now());
                (state.checked, state.failures) = (at, 0);
            }
            None => state.failures += 1,
        });
    }

    /// Rechecks the licence at launch and every hour, and ends the trial on time.
    async fn watch(app: &AppHandle) {
        let begun = {
            let state = lock(&paywall(app).state);
            state.license.raw().is_none() && !earlier(&state).is_null()
        };
        if begun {
            let _ = online(app, "trial", "").await;
        }
        loop {
            let (due, wait) = {
                let mut state = lock(&paywall(app).state);
                let now = state.license.now(unix_now());
                if state.ends() > 0 {
                    state.license.mark(unix_now());
                }
                let pause = if state.failures == 0 { 3600 } else { 60 << state.failures.min(5) };
                let dated = state.license.raw().is_some() || state.ends() > 0 || state.license.behind(unix_now());
                let due = dated && now >= state.checked + pause;
                if due {
                    state.checked = now;
                }
                let left = state.ends() / 1000 - now;
                (due, if left > 0 { left.min(60) } else { 60 })
            };
            if due {
                refresh(app).await;
            }
            publish(app);
            let _ = tokio::time::timeout(Duration::from_secs(wait as u64), paywall(app).wake.notified()).await;
        }
    }

    async fn poll(app: AppHandle, secret: String) {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let current = |state: &State| state.pairing.as_ref().is_some_and(|p| p.secret == secret);
            if !current(&lock(&paywall(&app).state)) {
                return;
            }
            let reply = call(&app, "pair/poll", json!({ "secret": secret })).await;
            if !current(&lock(&paywall(&app).state)) {
                return;
            }
            match reply {
                Ok(reply) if reply["token"].is_string() => {
                    lock(&paywall(&app).state).pairing = None;
                    accept(&app, &reply);
                    return;
                }
                Err(Failure::Refused(..)) => return update(&app, |state| state.pairing = None),
                _ => {}
            }
        }
    }

    #[cfg(target_os = "android")]
    async fn store(app: &AppHandle, operation: &str) -> Result<(), String> {
        let (handle, operation) = (app.clone(), operation.to_owned());
        let reply = tauri::async_runtime::spawn_blocking(move || handle.state::<crate::mobile::Player>().access(&operation)).await.map_err(|e| e.to_string())??;
        lock(&paywall(app).state).store = reply;
        Ok(())
    }

    /// A trial begun before the server kept the date goes on from where it was.
    fn earlier(state: &State) -> Value {
        state.store["started"].as_i64().filter(|&started| started > 0).map_or(Value::Null, |started| (started / 1000).into())
    }

    async fn online(app: &AppHandle, operation: &str, value: &str) -> Result<(), Failure> {
        match operation {
            "trial" => {
                let started = earlier(&lock(&paywall(app).state));
                let reply = call(app, "trial", json!({ "started": started })).await?;
                accept(app, &reply);
            }
            "activate" => {
                let reply = call(app, "activate", json!({ "key": value })).await?;
                accept(app, &reply);
            }
            "pair" => {
                let reply = call(app, "pair", json!({})).await?;
                let (Some(code), Some(secret), Some(expires)) = (reply["code"].as_str(), reply["secret"].as_str(), reply["expires"].as_i64()) else {
                    return Err(Failure::Unreachable);
                };
                let pairing = Pairing { code: code.into(), secret: secret.into(), expires };
                update(app, |state| state.pairing = Some(pairing));
                tauri::async_runtime::spawn(poll(app.clone(), secret.into()));
            }
            _ => {
                let (provider, receipt) = {
                    let state = lock(&paywall(app).state);
                    (if state.channel.name() == "play" { "google" } else { "apple" }, state.store["receipt"].clone())
                };
                if receipt.is_null() {
                    return Err(Failure::Refused(404, "receipt".into()));
                }
                let reply = call(app, "claim", json!({ "provider": provider, "receipt": receipt })).await?;
                update(app, |state| state.key = reply["key"].as_str().map(str::to_owned));
            }
        }
        Ok(())
    }

    pub async fn run(app: AppHandle, operation: &str, value: String) -> Result<Value, String> {
        #[cfg(apple_store)]
        if matches!(operation, "status" | "trial" | "buy" | "restore") {
            apple::request(operation)?;
            return Ok(publish(&app));
        }
        #[cfg(target_os = "android")]
        if matches!(operation, "status" | "buy" | "restore") && lock(&paywall(&app).state).channel == Channel::Play {
            store(&app, operation).await?;
            return Ok(publish(&app));
        }
        match operation {
            "cancel" => update(&app, |state| state.pairing = None),
            "status" => paywall(&app).wake.notify_one(),
            "buy" => {
                let url = url::Url::parse_with_params(&paywall(&app).api.page("/buy"), [("lang", value)]).map_err(|e| e.to_string())?;
                #[cfg(mobile)]
                crate::open_link(app.state(), url)?;
                #[cfg(desktop)]
                crate::open_link(url)?;
                update(&app, |state| state.status = "checkout");
            }
            "trial" | "activate" | "pair" | "share" => {
                {
                    let state = &mut lock(&paywall(&app).state);
                    if std::mem::replace(&mut state.busy, true) {
                        return Ok(state.snapshot());
                    }
                    state.status = "ready";
                }
                publish(&app);
                let failure = online(&app, operation, &value).await.err();
                update(&app, |state| {
                    state.busy = false;
                    match failure {
                        Some(Failure::Unreachable) => state.status = "error",
                        Some(Failure::Refused(..)) => state.status = "invalid",
                        None => {}
                    }
                });
                paywall(&app).wake.notify_one();
            }
            _ => return Err("Unknown operation".into()),
        }
        Ok(publish(&app))
    }

    #[cfg(apple_store)]
    pub mod apple {
        use std::ffi::{CStr, CString, c_char};

        use super::*;

        unsafe extern "C" {
            fn nightglass_access(operation: *const c_char, report: extern "C" fn(*const c_char));
        }

        pub fn request(operation: &str) -> Result<(), String> {
            let operation = CString::new(operation).map_err(|_| "Invalid input")?;
            unsafe { nightglass_access(operation.as_ptr(), report) };
            Ok(())
        }

        extern "C" fn report(pointer: *const c_char) {
            let Some(app) = APP.get() else { return };
            let Ok(store) = serde_json::from_slice(unsafe { CStr::from_ptr(pointer) }.to_bytes()) else { return };
            update(app, |state| {
                state.store = store;
                state.status = "ready";
            });
        }
    }
}
