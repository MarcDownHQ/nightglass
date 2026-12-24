use std::time::Duration;

use nightglass_plugin_host::PluginStatus;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::State;
use url::Url;

use crate::{Install, Plugins, Registry, plugin_transfer::LIMIT};

pub(super) const INVALID: &str = "Invalid plugin update.";
pub(super) const CHANGED: &str = "The plugin or release changed. Check again.";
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
    registry.install(std::path::Path::new(&plugin.file), bytes, Install::Update(plugin, &offer.version)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use nightglass_plugin_host::UpdateSource;

    fn component(version: &str, url: &str) -> Vec<u8> {
        let mut bytes = include_bytes!("../../plugin-host/tests/fixtures/example-0.6.0.wasm").to_vec();
        let name = b"nightglass.update";
        let metadata = serde_json::json!({"version": version, "manifest": url}).to_string();
        let len = name.len() + 1 + metadata.len();
        assert!(len < 128);
        bytes.extend([0, len as u8, name.len() as u8]);
        bytes.extend(name);
        bytes.extend(metadata.as_bytes());
        bytes
    }

    fn offer(bytes: &[u8]) -> Offer {
        Offer { version: Version::new(1, 1, 0), sha256: format!("{:x}", Sha256::digest(bytes)) }
    }

    #[test]
    fn only_a_newer_semantic_version_with_a_valid_download_is_offered() {
        let check = |version: &str, url: &str, sha256: &str| {
            let doc = serde_json::json!({ "version": version, "url": url, "sha256": sha256 });
            Release::newer(doc.to_string().as_bytes(), &Version::new(1, 9, 0))
        };
        let hash = "a".repeat(64);
        let url = "https://example.org/plugin.wasm";
        assert!(check("1.10.0", url, &hash).unwrap().is_some());
        for version in ["1.8.9", "1.9.0", "1.9.0+build", "1.9.0-beta"] {
            assert!(check(version, url, &hash).unwrap().is_none());
        }
        assert!(check("invalid", url, &hash).is_err());
        assert!(check("2.0.0", url, "bad").is_err());
        assert!(check("2.0.0", "http://example.org/test.wasm", &hash).is_err());
        assert!(check("2.0.0", "https://user@example.org/test.wasm", &hash).is_err());
    }

    #[tokio::test]
    async fn updates_only_the_approved_component_and_keeps_its_local_filename() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("renamed.wasm");
        let feed = "https://example.org/update.json";
        for url in ["http://example.org", "https://user@example.org", "https://example.org/?x=1", "invalid"] {
            std::fs::write(&path, component("1.0.0", url)).unwrap();
            assert!(UpdateSource::read(&path).is_none());
        }
        let old = component("1.0.0", feed);
        std::fs::write(&path, &old).unwrap();
        let registry = crate::load_plugins(root.path().to_owned(), root.path().join("data"), &nightglass_core::Http::new());
        let installed = registry.loaded.read().await.plugins[0].clone();
        let bytes = component("1.1.0", feed);
        assert!(apply(&registry, &installed, offer(&old), &bytes).await.is_err());
        for bad in [component("1.1.0", "https://other.example.org"), component("1.2.0", feed), b"broken".to_vec()] {
            assert!(apply(&registry, &installed, offer(&bad), &bad).await.is_err());
        }
        let mut other = bytes.clone();
        let id = other.windows(9).position(|w| w == b"json-list").unwrap();
        other[id..id + 9].copy_from_slice(b"other-abc");
        assert!(apply(&registry, &installed, offer(&other), &other).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        std::fs::remove_file(&path).unwrap();
        assert!(apply(&registry, &installed, offer(&bytes), &bytes).await.is_err());
        assert!(!path.exists());
        let mut replacement = old.clone();
        replacement.extend([0, 2, 1, b'x']);
        std::fs::write(&path, &replacement).unwrap();
        assert!(apply(&registry, &installed, offer(&bytes), &bytes).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), replacement);
        std::fs::write(&path, &old).unwrap();
        let updated = apply(&registry, &installed, offer(&bytes), &bytes).await.unwrap();
        assert_eq!(updated.installed, ["json-list"]);
        assert_eq!(updated.plugins[0].file, "renamed.wasm");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(apply(&registry, &installed, offer(&bytes), &bytes).await.is_err());
        registry.reload(Some("renamed.wasm")).await.unwrap();
        assert!(apply(&registry, &installed, offer(&bytes), &bytes).await.is_err());
        assert!(!path.exists());
    }
}
