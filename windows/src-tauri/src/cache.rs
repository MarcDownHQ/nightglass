//! The last catalog and guide each source returned, so the screens fill at launch and the network
//! only refreshes them. Encrypted like the sources: Xtream stream URLs carry the password.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use tokio::sync::oneshot;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tauri::{AppHandle, Manager};

use crate::sources::protect;

fn path(app: &AppHandle, kind: &str, id: &str) -> Result<PathBuf, String> {
    // Source ids are UUIDs; anything else must not become a path.
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("Invalid cache id: {id}"));
    }
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(format!("{kind}-{id}.bin")))
}

pub fn read<T: DeserializeOwned>(app: &AppHandle, kind: &str, id: &str) -> Option<T> {
    let sealed = std::fs::read(path(app, kind, id).ok()?).ok()?;
    let json = protect(sealed, false).ok()?;
    serde_json::from_slice(&json).ok()
}

/// Unix ms of the last time it was written.
pub fn written(app: &AppHandle, kind: &str, id: &str) -> Option<i64> {
    let at = std::fs::metadata(path(app, kind, id).ok()?).ok()?.modified().ok()?;
    Some(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
}

type Pending = HashMap<(String, &'static str), oneshot::Sender<()>>;
static PENDING: LazyLock<Mutex<Pending>> = LazyLock::new(Mutex::default);

pub struct Refresh {
    id: String,
    pub cancelled: oneshot::Receiver<()>,
}

impl Refresh {
    pub fn start(id: String, kind: &'static str) -> Self {
        let (sender, cancelled) = oneshot::channel();
        let mut pending = PENDING.lock().unwrap();
        pending.retain(|_, sender| !sender.is_closed());
        pending.insert((id.clone(), kind), sender);
        Self { id, cancelled }
    }

    /// Runs `publish` unless a newer refresh began or the source was removed.
    pub fn commit(&mut self, publish: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let _pending = PENDING.lock().unwrap();
        if matches!(self.cancelled.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
            publish()?;
        }
        Ok(())
    }

    pub fn write<T: Serialize>(&mut self, app: &AppHandle, kind: &str, value: &T) -> Result<(), String> {
        let path = path(app, kind, &self.id)?;
        let sealed = protect(serde_json::to_vec(value).map_err(|e| e.to_string())?, true)?;
        let dir = path.parent().expect("cache dir");
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(&sealed).map_err(|e| e.to_string())?;
        self.commit(|| tmp.persist(path).map(|_| ()).map_err(|e| e.to_string()))
    }
}

fn invalidate(id: &str, remove: impl FnOnce()) {
    let mut pending = PENDING.lock().unwrap();
    pending.retain(|(source, _), _| source != id);
    remove();
}

/// What is being asked for `id` is no longer wanted. What is kept stays.
pub fn stop(id: &str) {
    invalidate(id, || {});
}

pub fn drop(app: &AppHandle, id: &str) {
    invalidate(id, || {
        for kind in ["catalog", "guide", "epgchannels", "details"] {
            if let Ok(p) = path(app, kind, id) {
                let _ = std::fs::remove_file(p);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_refresh_can_publish_until_removal() {
        let id = "test-cache";
        let mut old = Refresh::start(id.into(), "catalog");
        let mut guide = Refresh::start(id.into(), "guide");
        let mut new = Refresh::start(id.into(), "catalog");
        let mut other = Refresh::start("other".into(), "catalog");
        let mut published = Vec::new();
        let mut publish = |refresh: &mut Refresh, label| {
            refresh.commit(|| {
                published.push(label);
                Ok(())
            }).unwrap();
        };
        publish(&mut new, "new");
        publish(&mut old, "stale");
        publish(&mut guide, "guide");
        invalidate(id, || {});
        publish(&mut new, "removed");
        publish(&mut guide, "removed guide");
        publish(&mut other, "other");
        assert_eq!(published, ["new", "guide", "other"]);
    }
}
