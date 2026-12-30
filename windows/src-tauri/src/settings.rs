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
type Imported = (Vec<Source>, Option<Preferences>, Vec<String>);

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
#[serde(untagged, rename_all_fields = "camelCase")]
pub(super) enum Export {
    Saved { sources: usize, plugins: usize },
    Missing { plugin_error: String },
}

async fn backup(registry: &Registry, sources: Vec<Source>, prefs: Preferences, skip_plugins: bool) -> Result<Backup, String> {
    let plugins = if skip_plugins { Vec::new() } else { settings_plugins::collect(registry).await? };
    Ok(Backup { app: "Nightglass".into(), version: 3, sources, prefs: Some(prefs), plugins })
}

#[tauri::command]
pub(super) async fn settings_export(
    _app: AppHandle, registry: State<'_, Registry>, path: String, sources: Vec<Source>, prefs: Preferences,
    skip_plugins: Option<bool>,
) -> Result<Export, String> {
    let backup = match backup(&registry, sources, prefs, skip_plugins.unwrap_or_default()).await {
        Ok(doc) => doc,
        Err(plugin_error) => return Ok(Export::Missing { plugin_error }),
    };
    let counts = Export::Saved { sources: backup.sources.len(), plugins: backup.plugins.len() };
    let data = backup.encode()?;
    #[cfg(target_os = "android")]
    _app.state::<crate::mobile::Player>().settings_export(&_app, &path, &data)?;
    #[cfg(not(target_os = "android"))]
    write_file(&path, &data).map_err(|e| e.to_string())?;
    Ok(counts)
}

/// The last requests made to providers, for a viewer one of them refuses: see `Journal`.
#[tauri::command]
pub(super) async fn connection_report(_app: AppHandle, http: State<'_, nightglass_core::Http>, path: String) -> Result<(), String> {
    let report = http.journal().report(&format!("{} on {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    #[cfg(target_os = "android")]
    _app.state::<crate::mobile::Player>().settings_export(&_app, &path, report.as_bytes())?;
    #[cfg(not(target_os = "android"))]
    write_file(&path, report.as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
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
    let data = _app.state::<crate::mobile::Player>().settings_import(&_app, &path, LIMIT)?;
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
    let installed = match choice {
        Choice::Cancel => return Ok(None),
        Choice::WithPlugins => settings_plugins::restore(&registry, backup.plugins).await?,
        Choice::Settings => Vec::new(),
    };
    Ok(Some((backup.sources, backup.prefs, installed)))
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn exporting_without_plugins_is_explicit_when_collection_fails() {
        let root = tempfile::tempdir().unwrap();
        let registry = crate::load_plugins(root.path().join("plugins"), root.path().join("data"), &nightglass_core::Http::new());
        let component = include_bytes!("../../plugin-host/tests/fixtures/example-0.6.0.wasm");
        registry.install(std::path::Path::new(".panel.wasm"), component, crate::Install::Add).await.unwrap();
        assert!(registry.get("json-list").await.is_ok());
        let sources = vec![Source::new("Panel", "xtream", Default::default())];
        let prefs = Preferences::from([("language".to_owned(), "fr".to_owned())]);
        let error = backup(&registry, sources.clone(), prefs.clone(), false).await.err().unwrap();
        let response = serde_json::to_value(Export::Missing { plugin_error: error }).unwrap();
        assert_eq!(response["pluginError"], "Invalid plugin in settings.");
        let doc = backup(&registry, sources.clone(), prefs.clone(), true).await.unwrap();
        assert!(doc.plugins.is_empty());
        assert_eq!(doc.sources, sources);
        assert_eq!(doc.prefs, Some(prefs));
    }

    #[test]
    fn backup_round_trips_xtream_even_without_page_preferences() {
        let config = ["username", "password"].map(|key| (key.to_owned(), Uuid::new_v4().to_string()));
        let source = Source::new("Panel", "xtream", config.into());
        let doc = Backup {
            app: "Nightglass".into(), version: 3, sources: vec![source.clone()],
            prefs: Some(Preferences::new()), plugins: Vec::new(),
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nightglass-settings.json");
        let path = file.to_str().unwrap();
        std::fs::write(path, vec![b'x'; 8192]).unwrap();
        write_file(path, &doc.encode().unwrap()).unwrap();
        let parsed = Backup::decode(&read_file(path).unwrap()).unwrap();
        let pending = Pending::default();
        let preview = pending.preview(parsed).unwrap();
        assert_eq!(preview.sources, 1);
        assert!(preview.plugins.is_empty());
        assert_eq!(pending.take(&preview.id).unwrap().sources, [source]);
        assert!(pending.take(&preview.id).is_err());
    }

    #[test]
    fn imports_previous_files_and_never_uses_another_previews_plugins() {
        let old = br#"{"app":"Nightglass","version":2,"sources":[],"prefs":{"language":"fr"}}"#;
        let pending = Pending::default();
        let a = pending.preview(Backup::decode(old).unwrap()).unwrap();
        let b = pending.preview(Backup::decode(old).unwrap()).unwrap();
        assert!(pending.take(&a.id).is_err());
        assert_eq!(pending.take(&b.id).unwrap().prefs.unwrap()["language"], "fr");
        assert!(Backup::decode(br#"{"app":"Other","sources":[]}"#).is_err());
        assert!(Backup::decode(br#"{"app":"Nightglass","version":999,"sources":[]}"#).is_err());
        assert!(Backup::decode(br#"{"app":"Nightglass","sources":[{}]}"#).is_err());
    }
}
