use std::time::Duration;

use nightglass_plugin_host::{PluginStatus, UpdateSource};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::State;
use url::Url;

use crate::{Plugins, Registry, plugin_transfer::LIMIT};

const INVALID: &str = "Invalid plugin update.";
const CHANGED: &str = "The plugin or release changed. Check again.";
const FAILED: &str = "Could not download the plugin update.";

#[derive(Deserialize)]
struct Release {
    version: Version,
    url: Url,
    sha256: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub struct Offer {
    version: Version,
    sha256: String,
}

impl Release {
    fn newer(bytes: &[u8], current: &Version) -> Result<Option<Self>, String> {
        let release: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if release.url.scheme() != "https" || !release.url.username().is_empty() || release.url.password().is_some()
            || release.sha256.len() != 64 || !release.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(INVALID.into());
        }
        Ok(release.version.cmp_precedence(current).is_gt().then_some(release))
    }

    fn offer(&self) -> Offer {
        Offer { version: self.version.clone(), sha256: self.sha256.clone() }
    }
}

async fn get(url: Url, limit: usize) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .referer(false)
        .timeout(Duration::from_secs(60))
        .build().map_err(|_| FAILED)?;
    let mut response = client.get(url).send().await.map_err(|_| FAILED)?;
    if !response.status().is_success() {
        return Err(FAILED.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| FAILED)? {
        if bytes.len() + chunk.len() > limit {
            return Err(INVALID.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn latest(registry: &Registry, file: &str) -> Result<(PluginStatus, Option<Release>), String> {
    let plugin = registry.loaded.read().await.plugins.iter().find(|p| p.file == file).cloned().ok_or(CHANGED)?;
    let source = plugin.update.as_ref().ok_or(CHANGED)?;
    let bytes = get(source.manifest.clone(), 32 << 10).await?;
    let release = Release::newer(&bytes, &source.version)?;
    Ok((plugin, release))
}

#[tauri::command]
pub async fn plugin_check(registry: State<'_, Registry>, file: String) -> Result<Option<Offer>, String> {
    let (_, release) = latest(&registry, &file).await?;
    Ok(release.map(|r| r.offer()))
}

#[tauri::command]
pub async fn plugin_update(registry: State<'_, Registry>, file: String, offer: Offer) -> Result<Plugins, String> {
    let (plugin, release) = latest(&registry, &file).await?;
    let release = release.filter(|r| r.offer() == offer).ok_or(CHANGED)?;
    let bytes = get(release.url, LIMIT).await?;
    apply(&registry, &plugin, offer, &bytes).await
}

async fn apply(registry: &Registry, plugin: &PluginStatus, offer: Offer, bytes: &[u8]) -> Result<Plugins, String> {
    if !format!("{:x}", Sha256::digest(bytes)).eq_ignore_ascii_case(&offer.sha256) {
        return Err(INVALID.into());
    }
    let source = plugin.update.as_ref().ok_or(CHANGED)?;
    let expected = UpdateSource { version: offer.version, manifest: source.manifest.clone() };
    let dir = tempfile::tempdir_in(&registry.dir).map_err(|_| FAILED)?;
    let path = dir.path().join(&plugin.file);
    std::fs::write(&path, bytes).map_err(|_| FAILED)?;
    if UpdateSource::read(&path).as_ref() != Some(&expected) {
        return Err(INVALID.into());
    }
    registry.install(&path, Some(plugin)).await
}
