use std::collections::BTreeMap;
use std::sync::Mutex;

use nightglass_core::{Source, lock};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
#[cfg(target_os = "android")]
use tauri::Manager;
use uuid::Uuid;

use crate::{Registry, settings_plugins::{self, BackupPlugin}};

const LIMIT: usize = 64 << 20;
const TOO_LARGE: &str = "The settings file exceeds 64 MB.";
const INVALID: &str = "Not a Nightglass settings file.";
type Preferences = BTreeMap<String, String>;
type Imported = (Vec<Source>, Option<Preferences>);

#[derive(Serialize, Deserialize)]
struct Backup {
    app: String,
    #[serde(default)]
    version: u32,
    sources: Vec<Source>,
    prefs: Option<Preferences>,
    #[serde(default)]
    plugins: Vec<BackupPlugin>,
}

impl Backup {
    fn encode(&self) -> Result<Vec<u8>, String> {
        let data = serde_json::to_vec(self).map_err(|_| INVALID)?;
        if data.len() > LIMIT {
            return Err(TOO_LARGE.into());
        }
        Ok(data)
    }

    fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > LIMIT {
            return Err(TOO_LARGE.into());
        }
        let doc: Self = serde_json::from_slice(data).map_err(|_| INVALID)?;
        if doc.app != "Nightglass" || doc.version > 3 {
            return Err(INVALID.into());
        }
        Ok(doc)
    }
}

pub(super) fn write_file(path: &str, data: &[u8]) -> std::io::Result<()> {
    use std::{io::Write, path::Path};
    let path = Path::new(path);
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(data)?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn read_file(path: &str) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(LIMIT as u64 + 1).read_to_end(&mut data)?;
    Ok(data)
}

#[derive(Serialize)]
pub(super) struct Counts {
    sources: usize,
    plugins: usize,
}

#[tauri::command]
pub(super) async fn settings_export(
    _app: AppHandle, registry: State<'_, Registry>, path: String, sources: Vec<Source>, prefs: Preferences,
) -> Result<Counts, String> {
    let plugins = settings_plugins::collect(&registry).await?;
    let counts = Counts { sources: sources.len(), plugins: plugins.len() };
    let backup = Backup { app: "Nightglass".into(), version: 3, sources, prefs: Some(prefs), plugins };
    let data = backup.encode()?;
    #[cfg(target_os = "android")]
    _app.state::<crate::android::Player>().settings_export(&_app, &path, &data)?;
    #[cfg(not(target_os = "android"))]
    write_file(&path, &data).map_err(|e| e.to_string())?;
    Ok(counts)
}

#[derive(Default)]
pub(super) struct Pending(Mutex<Option<(Uuid, Backup)>>);

#[derive(Serialize)]
pub(super) struct Preview {
    id: String,
    sources: usize,
    plugins: Vec<String>,
}

impl Pending {
    fn preview(&self, backup: Backup) -> Result<Preview, String> {
        let plugins = settings_plugins::validate(&backup.plugins)?;
        let id = Uuid::new_v4();
        let preview = Preview { id: id.to_string(), sources: backup.sources.len(), plugins };
        *lock(&self.0) = Some((id, backup));
        Ok(preview)
    }

    fn take(&self, id: &str) -> Result<Backup, String> {
        lock(&self.0)
            .take_if(|(token, _)| token.to_string() == id)
            .map(|(_, doc)| doc)
            .ok_or_else(|| "This settings preview has expired.".into())
    }
}

#[tauri::command(async)]
pub(super) fn settings_import(_app: AppHandle, pending: State<'_, Pending>, path: String) -> Result<Preview, String> {
    #[cfg(target_os = "android")]
    let data = _app.state::<crate::android::Player>().settings_import(&_app, &path, LIMIT)?;
    #[cfg(not(target_os = "android"))]
    let data = read_file(&path).map_err(|e| e.to_string())?;
    let backup = Backup::decode(&data)?;
    drop(data);
    pending.preview(backup)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Choice {
    Cancel,
    Settings,
    WithPlugins,
}

#[tauri::command]
pub(super) async fn settings_finish(
    registry: State<'_, Registry>, pending: State<'_, Pending>, id: String, choice: Choice,
) -> Result<Option<Imported>, String> {
    let backup = pending.take(&id)?;
    match choice {
        Choice::Cancel => return Ok(None),
        Choice::WithPlugins => settings_plugins::restore(&registry, backup.plugins).await?,
        Choice::Settings => {}
    }
    Ok(Some((backup.sources, backup.prefs)))
}
