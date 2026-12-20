use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI64, Ordering};
use tauri::{AppHandle, Emitter, Manager};

use crate::{Mpv, tiles, unix_now};

static APP: OnceLock<AppHandle> = OnceLock::new();
static UNTIL: AtomicI64 = AtomicI64::new(0);

unsafe extern "C" {
    fn nightglass_access(operation: *const c_char, key: *const c_char, report: extern "C" fn(*const c_char));
}

pub fn setup(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

pub fn request(operation: String, key: Option<String>) -> Result<bool, String> {
    let text = |value| CString::new(value).map_err(|_| "Invalid input".to_string());
    let action = text(operation)?;
    let value = text(key.unwrap_or_default())?;
    unsafe { nightglass_access(action.as_ptr(), value.as_ptr(), report) };
    Ok(true)
}

fn allowed() -> bool {
    unix_now() < UNTIL.load(Ordering::Acquire)
}

pub fn require_playback() -> Result<(), String> {
    if allowed() {
        return Ok(());
    }
    if let Some(app) = APP.get() {
        let _ = app.emit_to("main", "mac-locked", ());
    }
    Err("Unlock playback".into())
}

extern "C" fn report(pointer: *const c_char) {
    let Some(app) = APP.get() else { return };
    let bytes = unsafe { CStr::from_ptr(pointer) }.to_bytes();
    let Ok(state) = serde_json::from_slice::<serde_json::Value>(bytes) else { return };
    let until = match state["access"].as_str() {
        Some("owned") => i64::MAX,
        Some("trial") => state["ends"].as_i64().unwrap_or_default() / 1000,
        _ => 0,
    };
    let previous = UNTIL.swap(until, Ordering::AcqRel);
    if previous != 0 && until == 0 {
        tauri::async_runtime::spawn_blocking(move || {
            if !allowed() {
                let _ = app.state::<Mpv>().command(&["stop"]);
                for i in 0..tiles::MAX {
                    if let Some(mpv) = app.state::<tiles::Tiles>().mpv(i) {
                        let _ = mpv.command(&["stop"]);
                    }
                }
            }
        });
    }
    let _ = app.emit_to("main", "mac-access", state);
}
