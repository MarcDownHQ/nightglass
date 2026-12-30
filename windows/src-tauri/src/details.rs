//! What Xtream panels said about titles whose page was opened, so that opening one again asks for nothing. Encrypted like
//! the catalogues: an episode's address carries the password.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Mutex, MutexGuard};

use nightglass_core::{Episode, Info, IptvError, Source};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::cache;

const KIND: &str = "details";
const HOUR: i64 = 3_600;
const TITLES: usize = 300;
const BYTES: usize = 4 << 20;

pub trait Detail: Serialize + DeserializeOwned + Send + 'static {
    /// Seconds an answer is good for.
    const LASTS: i64;
    fn is_empty(&self) -> bool;
}

impl Detail for Info {
    const LASTS: i64 = 7 * 24 * HOUR;
    fn is_empty(&self) -> bool {
        *self == Info::default()
    }
}

impl Detail for Vec<Episode> {
    const LASTS: i64 = 6 * HOUR;
    fn is_empty(&self) -> bool {
        self.is_empty()
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Answer {
    at: i64,
    json: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Kept(HashMap<String, Answer>);

impl Kept {
    fn get<T: Detail>(&self, title: &str, now: i64) -> Option<T> {
        let answer = self.0.get(title).filter(|answer| (now - T::LASTS..=now).contains(&answer.at))?;
        serde_json::from_str(&answer.json).ok()
    }

    fn put(&mut self, title: String, json: String, now: i64) {
        self.0.insert(title, Answer { at: now, json });
        let mut bytes: usize = self.0.values().map(|answer| answer.json.len()).sum();
        while self.0.len() > TITLES || bytes > BYTES {
            let Some(oldest) = self.0.iter().min_by_key(|(_, answer)| answer.at).map(|(title, _)| title.clone()) else { return };
            bytes -= self.0.remove(&oldest).map_or(0, |answer| answer.json.len());
        }
    }
}

/// By source cache key.
#[derive(Default)]
pub struct Details(Mutex<HashMap<String, Kept>>);

impl Details {
    fn open(&self) -> MutexGuard<'_, HashMap<String, Kept>> {
        nightglass_core::lock(&self.0)
    }

    /// What is kept about `title`, or else what `ask` answers. `again`: whatever is kept.
    pub async fn of<T: Detail>(&self, app: AppHandle, source: &Source, title: String, again: bool, ask: impl Future<Output = Result<T, IptvError>>) -> Result<T, IptvError> {
        if source.provider != "xtream" {
            return ask.await;
        }
        let key = source.cache_key();
        if !self.open().contains_key(&key) {
            let (app, id) = (app.clone(), key.clone());
            let kept = tauri::async_runtime::spawn_blocking(move || cache::read(&app, KIND, &id)).await.ok().flatten().unwrap_or_default();
            if let Entry::Vacant(entry) = self.open().entry(key.clone()) {
                entry.insert(kept);
            }
        }
        if !again && let Some(known) = self.open().get(&key).and_then(|kept| kept.get(&title, crate::unix_now())) {
            return Ok(known);
        }
        let answer = ask.await?;
        if !answer.is_empty() && let Ok(json) = serde_json::to_string(&answer) {
            self.keep(app, key, |kept| kept.put(title, json, crate::unix_now()));
        }
        Ok(answer)
    }

    /// The viewer asked for everything again.
    pub fn forget(&self, app: AppHandle, source: &Source) {
        if source.provider != "xtream" {
            return;
        }
        let key = source.cache_key();
        self.open().insert(key.clone(), Kept::default());
        self.keep(app, key, |_| {});
    }

    /// The source is gone: an answer still on its way is not kept.
    pub fn drop(&self, key: &str) {
        self.open().remove(key);
    }

    fn keep(&self, app: AppHandle, key: String, change: impl FnOnce(&mut Kept)) {
        let mut open = self.open();
        let Some(kept) = open.get_mut(&key) else { return };
        change(kept);
        let kept = kept.clone();
        // While `open` is held: the last write to start has every answer.
        let mut refresh = cache::Refresh::start(key, KIND);
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = refresh.write(&app, KIND, &kept) {
                log::warn!("details cache: {e}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_kept_for_a_while_and_the_oldest_go_first() {
        let mut kept = Kept::default();
        let json = |plot: &str| serde_json::to_string(&Info { plot: Some(plot.into()), ..Info::default() }).unwrap();
        kept.put("movie:1".into(), json("A heist."), 1_000);
        assert_eq!(kept.get::<Info>("movie:1", 1_000 + Info::LASTS).unwrap().plot.unwrap(), "A heist.");
        assert!(kept.get::<Info>("movie:1", 1_001 + Info::LASTS).is_none());
        assert!(kept.get::<Info>("movie:1", 999).is_none(), "a clock set back");
        assert!(kept.get::<Info>("movie:2", 1_000).is_none());

        for i in 0..TITLES {
            kept.put(format!("series:{i}"), json("x"), 2_000 + i as i64);
        }
        assert_eq!(kept.0.len(), TITLES);
        assert!(!kept.0.contains_key("movie:1") && kept.0.contains_key("series:0"));
        kept.put("series:big".into(), json(&"x".repeat(BYTES - 1_000)), 9_000);
        assert!(kept.0.contains_key("series:big") && kept.0.len() < 40);
    }
}
