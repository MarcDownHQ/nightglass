use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tokio::{fs, io::AsyncReadExt};

use crate::{Install, Registry, plugin_transfer::LIMIT};

const TOTAL: usize = 32 << 20;
const INVALID: &str = "Invalid plugin in settings.";
const TOO_LARGE: &str = "Settings support up to 16 MB per plugin and 32 MB of plugins in total.";
const READ_FAILED: &str = "Could not read the installed plugin.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BackupPlugin {
    file: String,
    id: String,
    #[serde(with = "binary")]
    wasm: Vec<u8>,
}

mod binary {
    use base64::{Engine, display::Base64Display, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&Base64Display::new(bytes, &STANDARD))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.len() > super::LIMIT.div_ceil(3) * 4 {
            return Err(D::Error::custom(super::TOO_LARGE));
        }
        STANDARD.decode(text).map_err(|_| D::Error::custom(super::INVALID))
    }
}

fn check_file(file: &str) -> Result<(), String> {
    if file.len() > 200 || file.starts_with('.') || !file.ends_with(".wasm")
        || file.contains(['/', '\\', ':']) || file.chars().any(char::is_control)
    {
        return Err(INVALID.into());
    }
    Ok(())
}

pub(super) fn validate(plugins: &[BackupPlugin]) -> Result<Vec<String>, String> {
    let mut files = HashSet::new();
    let mut ids = HashSet::new();
    let mut total = 0;
    for plugin in plugins {
        check_file(&plugin.file)?;
        if plugin.wasm.len() > LIMIT || total + plugin.wasm.len() > TOTAL {
            return Err(TOO_LARGE.into());
        }
        total += plugin.wasm.len();
        if plugin.id.is_empty() || !plugin.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || !files.insert(plugin.file.to_lowercase()) || !ids.insert(&plugin.id)
            || !plugin.wasm.starts_with(b"\0asm\r\0\x01\0")
        {
            return Err(INVALID.into());
        }
    }
    Ok(plugins.iter().map(|p| p.file.clone()).collect())
}

async fn check_directory(dir: &Path) -> Result<(), String> {
    match fs::symlink_metadata(dir).await {
        Ok(meta) if meta.is_dir() => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        _ => Err("Invalid plugins folder.".into()),
    }
}

pub(super) async fn collect(registry: &Registry) -> Result<Vec<BackupPlugin>, String> {
    let loaded = registry.loaded.read().await;
    let mut plugins = Vec::new();
    let mut remaining = TOTAL;
    for status in &loaded.plugins {
        let Some(id) = &status.id else { continue };
        check_directory(&registry.dir).await?;
        check_file(&status.file)?;
        let path = registry.dir.join(&status.file);
        let meta = fs::symlink_metadata(&path).await.map_err(|_| READ_FAILED)?;
        if !meta.is_file() {
            return Err(READ_FAILED.into());
        }
        let limit = remaining.min(LIMIT);
        if meta.len() > limit as u64 {
            return Err(TOO_LARGE.into());
        }
        let file = fs::File::open(path).await.map_err(|_| READ_FAILED)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let opened = file.metadata().await.map_err(|_| READ_FAILED)?;
            if (opened.dev(), opened.ino()) != (meta.dev(), meta.ino()) {
                return Err(READ_FAILED.into());
            }
        }
        let mut wasm = Vec::with_capacity(meta.len() as usize);
        file.take(limit as u64 + 1).read_to_end(&mut wasm).await.map_err(|_| READ_FAILED)?;
        if wasm.len() > limit {
            return Err(TOO_LARGE.into());
        }
        remaining -= wasm.len();
        plugins.push(BackupPlugin { file: status.file.clone(), id: id.clone(), wasm });
    }
    validate(&plugins)?;
    Ok(plugins)
}

const RESTORE_FAILED: &str = "Could not restore a plugin from settings.";

fn publish(stage: &Path, dir: &Path, files: &[String]) -> Result<(), String> {
    for (i, file) in files.iter().enumerate() {
        let saved = tempfile::TempPath::try_from_path(stage.join(file))
            .and_then(|path| path.persist_noclobber(dir.join(file)).map_err(Into::into));
        if saved.is_err() {
            for previous in &files[..i] {
                let _ = std::fs::remove_file(dir.join(previous));
            }
            return Err(RESTORE_FAILED.into());
        }
    }
    Ok(())
}

pub(super) async fn restore(registry: &Registry, mut plugins: Vec<BackupPlugin>) -> Result<Vec<String>, String> {
    validate(&plugins)?;
    let mut loaded = registry.loaded.write().await;
    plugins.retain(|p| loaded.providers.get(&p.id).is_err());
    if plugins.is_empty() {
        return Ok(Vec::new());
    }
    check_directory(&registry.dir).await?;
    fs::create_dir_all(&registry.dir).await.map_err(|_| RESTORE_FAILED)?;
    let stage = tempfile::tempdir_in(&registry.dir).map_err(|_| RESTORE_FAILED)?;
    let staged = Registry {
        dir: stage.path().to_owned(), http: registry.http.clone(), host: registry.host.clone(),
        loaded: std::sync::Arc::new(tauri::async_runtime::RwLock::new(crate::Loaded {
            providers: loaded.providers.clone(), plugins: loaded.plugins.clone(),
        })),
    };
    let mut files = Vec::new();
    let mut installed = Vec::new();
    for plugin in plugins {
        let occupied = match fs::symlink_metadata(registry.dir.join(&plugin.file)).await {
            Ok(_) => true,
            Err(e) if e.kind() == ErrorKind::NotFound => loaded.plugins.iter().any(|p| p.file == plugin.file),
            Err(_) => return Err(READ_FAILED.into()),
        };
        let file = if occupied { format!("restored-{}.wasm", uuid::Uuid::new_v4()) } else { plugin.file };
        staged.install(Path::new(&file), &plugin.wasm, Install::Restore(&plugin.id))
            .await.map_err(|_| RESTORE_FAILED)?;
        files.push(file);
        installed.push(plugin.id);
    }
    let mut prepared = staged.loaded.write().await;
    publish(stage.path(), &registry.dir, &files)?;
    std::mem::swap(&mut *loaded, &mut *prepared);
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const COMPONENT: &[u8] = include_bytes!("../../plugin-host/tests/fixtures/example-0.6.0.wasm");

    fn plugin(file: &str, id: &str) -> BackupPlugin {
        BackupPlugin { file: file.into(), id: id.into(), wasm: COMPONENT.to_vec() }
    }

    #[test]
    fn rejects_paths_duplicates_invalid_data_and_oversize_plugins() {
        for file in ["../other.wasm", r"..\other.wasm", "D:test.wasm", ".x.wasm", "x.js", "bad\n.wasm"] {
            assert!(validate(&[plugin(file, "json-list")]).is_err());
        }
        let first = || plugin("a.wasm", "one");
        assert!(validate(&[first(), plugin("A.wasm", "two")]).is_err());
        assert!(validate(&[first(), plugin("b.wasm", "one")]).is_err());
        assert!(validate(&[plugin("a.wasm", "bad/id")]).is_err());
        assert!(serde_json::from_str::<BackupPlugin>(r#"{"file":"p.wasm","id":"p","wasm":"!"}"#).is_err());
        let mut a = first();
        a.wasm.clear();
        assert!(validate(&[a]).is_err());
        let mut a = first();
        a.wasm.resize(LIMIT + 1, 0);
        assert!(validate(std::slice::from_ref(&a)).is_err());
        a.wasm.pop();
        let mut b = plugin("b.wasm", "two");
        b.wasm.resize(LIMIT, 0);
        assert!(validate(&[a, b, plugin("c.wasm", "three")]).is_err());
    }

    #[test]
    fn a_conflict_during_publication_removes_only_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir_in(dir.path()).unwrap();
        let files = ["a.wasm".to_owned(), "b.wasm".to_owned()];
        for name in &files {
            fs::write(stage.path().join(name), b"new").unwrap();
        }
        fs::write(dir.path().join("b.wasm"), b"existing").unwrap();
        assert!(publish(stage.path(), dir.path(), &files).is_err());
        assert!(!dir.path().join("a.wasm").exists());
        assert_eq!(fs::read(dir.path().join("b.wasm")).unwrap(), b"existing");
    }

    #[tokio::test]
    async fn a_broken_second_plugin_does_not_leave_the_first_installed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("plugins");
        let registry = crate::load_plugins(dir.clone(), root.path().join("data"), &nightglass_core::Http::new());
        let mut bad = plugin("bad.wasm", "incompatible");
        bad.wasm.truncate(8);
        let batch = vec![plugin("first.wasm", "json-list"), bad];
        assert!(validate(&batch).is_ok());
        assert!(restore(&registry, batch).await.is_err());
        assert!(!dir.join("first.wasm").exists());
        assert!(registry.get("json-list").await.is_err());
        assert!(registry.loaded.read().await.plugins.is_empty());
    }

    #[tokio::test]
    async fn missing_provider_is_restored_even_when_its_filename_is_taken() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("panel.wasm");
        fs::write(&path, b"existing").unwrap();
        let registry = crate::load_plugins(root.path().to_owned(), root.path().join("data"), &nightglass_core::Http::new());
        let batch = || vec![plugin("panel.wasm", "json-list")];
        assert_eq!(restore(&registry, batch()).await.unwrap(), ["json-list"]);
        assert!(restore(&registry, batch()).await.unwrap().is_empty());
        assert_eq!(fs::read(&path).unwrap(), b"existing");
        assert!(registry.get("json-list").await.is_ok());
        registry.reload(None).await.unwrap();
        assert!(registry.get("json-list").await.is_ok());
    }

    #[tokio::test]
    async fn only_working_binaries_round_trip_and_restore_never_replaces_a_plugin() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("plugins");
        let data = root.path().join("data");
        fs::create_dir(&dir).unwrap();
        fs::create_dir(&data).unwrap();
        fs::write(data.join("state"), b"private").unwrap();
        fs::write(dir.join("broken.wasm"), b"broken").unwrap();
        let path = dir.join("renamed.wasm");
        fs::write(&path, COMPONENT).unwrap();
        let registry = crate::load_plugins(dir.clone(), data, &nightglass_core::Http::new());
        let backup = collect(&registry).await.unwrap();
        assert_eq!(validate(&backup).unwrap(), ["renamed.wasm"]);
        let json = serde_json::to_vec(&backup).unwrap();
        let decode = || serde_json::from_slice::<Vec<BackupPlugin>>(&json).unwrap();
        registry.reload(Some("renamed.wasm")).await.unwrap();
        let mut wrong = decode();
        wrong[0].id = "other".into();
        assert!(restore(&registry, wrong).await.is_err());
        assert!(!path.exists());
        restore(&registry, decode()).await.unwrap();
        assert_eq!(fs::read(&path).unwrap(), COMPONENT);
        assert!(registry.get("json-list").await.is_ok());
        let mut renamed = decode();
        renamed[0].file = "duplicate.wasm".into();
        restore(&registry, renamed).await.unwrap();
        assert!(!dir.join("duplicate.wasm").exists());
        #[cfg(unix)]
        {
            fs::remove_file(&path).unwrap();
            let outside = root.path().join("outside.wasm");
            fs::write(&outside, COMPONENT).unwrap();
            std::os::unix::fs::symlink(outside, &path).unwrap();
            assert!(collect(&registry).await.is_err());
        }
    }
}
