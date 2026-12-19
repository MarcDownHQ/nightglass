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

pub(super) async fn restore(registry: &Registry, plugins: Vec<BackupPlugin>) -> Result<(), String> {
    validate(&plugins)?;
    for plugin in plugins {
        check_directory(&registry.dir).await?;
        if registry.loaded.read().await.providers.get(&plugin.id).is_ok() {
            continue;
        }
        match fs::symlink_metadata(registry.dir.join(&plugin.file)).await {
            Ok(_) => continue,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(READ_FAILED.into()),
        }
        registry.install(Path::new(&plugin.file), &plugin.wasm, Install::Restore(&plugin.id))
            .await.map_err(|_| "Could not restore a plugin from settings.")?;
    }
    Ok(())
}
