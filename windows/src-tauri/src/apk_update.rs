//! Android has no Tauri updater: a sideloaded APK offers the release's APK for its architecture and hands it to the
//! system installer, which only accepts it when it carries the installed app's signature.

use semver::Version;
use serde::{Deserialize, Serialize};
use url::Url;

const INVALID: &str = "Invalid app update.";

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Offer {
    version: Version,
}

#[derive(Deserialize)]
struct Feed {
    version: Version,
}

fn newer(feed: &[u8], current: &Version) -> Result<Option<Offer>, String> {
    let Feed { version } = serde_json::from_slice(feed).map_err(|_| INVALID)?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(INVALID.into());
    }
    Ok(version.cmp_precedence(current).is_gt().then_some(Offer { version }))
}

fn apk_url(offer: &Offer, abi: &str) -> Result<Url, String> {
    if !matches!(abi, "aarch64" | "armv7") {
        return Err(INVALID.into());
    }
    Url::parse(&format!("https://github.com/MarcDownHQ/nightglass/releases/download/v{}/nightglass-{abi}.apk", offer.version))
        .map_err(|_| INVALID.into())
}

#[cfg(target_os = "android")]
pub mod commands {
    use std::io::Write;
    use std::path::Path;
    use std::time::Duration;

    use tauri::ipc::Channel;
    use tauri::{AppHandle, Manager};

    use super::*;
    use crate::mobile::Player;

    const FEED: &str = "https://github.com/MarcDownHQ/nightglass/releases/latest/download/latest.json";
    const CHANGED: &str = "The release changed. Check again.";
    const FAILED: &str = "Could not download the app update.";
    const LIMIT: u64 = 512 << 20;

    fn client(timeout: Duration) -> Result<reqwest::Client, String> {
        reqwest::Client::builder().https_only(true).referer(false).timeout(timeout).build().map_err(|_| FAILED.into())
    }

    async fn abi(app: &AppHandle) -> Result<Option<String>, String> {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || app.state::<Player>().update_source())
            .await
            .map_err(|e| e.to_string())?
    }

    async fn latest(app: &AppHandle) -> Result<Option<Offer>, String> {
        let mut response = client(Duration::from_secs(30))?.get(FEED).send().await.map_err(|_| FAILED)?;
        if !response.status().is_success() {
            return Err(FAILED.into());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| FAILED)? {
            if bytes.len() + chunk.len() > 64 << 10 {
                return Err(INVALID.into());
            }
            bytes.extend_from_slice(&chunk);
        }
        newer(&bytes, &app.package_info().version)
    }

    async fn download(url: Url, path: &Path, progress: &Channel<f64>) -> Result<(), String> {
        let mut response = client(Duration::from_secs(30 * 60))?.get(url).send().await.map_err(|_| FAILED)?;
        if !response.status().is_success() {
            return Err(FAILED.into());
        }
        let total = response.content_length().filter(|&n| n <= LIMIT);
        std::fs::create_dir_all(path.parent().ok_or(FAILED)?).map_err(|_| FAILED)?;
        let mut file = std::fs::File::create(path).map_err(|_| FAILED)?;
        let (mut received, mut shown) = (0u64, 0u64);
        while let Some(chunk) = response.chunk().await.map_err(|_| FAILED)? {
            received += chunk.len() as u64;
            if received > LIMIT {
                return Err(INVALID.into());
            }
            file.write_all(&chunk).map_err(|_| FAILED)?;
            if let Some(total) = total {
                let percent = received * 100 / total.max(1);
                if percent != shown {
                    shown = percent;
                    let _ = progress.send(received as f64 / total as f64);
                }
            }
        }
        file.sync_all().map_err(|_| FAILED.into())
    }

    fn updates(app: &AppHandle) -> Result<std::path::PathBuf, String> {
        Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("updates"))
    }

    #[derive(Serialize)]
    pub struct Check {
        offer: Option<Offer>,
    }

    #[tauri::command]
    pub async fn apk_update_check(app: AppHandle, startup: bool) -> Result<Option<Check>, String> {
        if abi(&app).await?.is_none() {
            return Ok(None);
        }
        if startup {
            let _ = std::fs::remove_dir_all(updates(&app)?);
        }
        Ok(Some(Check { offer: latest(&app).await? }))
    }

    #[tauri::command]
    pub async fn apk_update_install(app: AppHandle, offer: Offer, on_progress: Channel<f64>) -> Result<(), String> {
        let abi = abi(&app).await?.ok_or(CHANGED)?;
        if latest(&app).await?.as_ref() != Some(&offer) {
            return Err(CHANGED.into());
        }
        let dir = updates(&app)?;
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(format!("nightglass-{abi}.apk"));
        download(apk_url(&offer, &abi)?, &path, &on_progress).await?;
        tauri::async_runtime::spawn_blocking(move || app.state::<Player>().install_apk(&path))
            .await
            .map_err(|e| e.to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(v: &str) -> Version {
        Version::parse(v).unwrap()
    }

    #[test]
    fn only_a_newer_release_is_offered() {
        let current = version("0.19.1");
        assert_eq!(newer(br#"{"version":"0.20.0","platforms":{}}"#, &current).unwrap(), Some(Offer { version: version("0.20.0") }));
        assert_eq!(newer(br#"{"version":"0.19.1"}"#, &current).unwrap(), None);
        assert_eq!(newer(br#"{"version":"0.18.0"}"#, &current).unwrap(), None);
        assert!(newer(br#"{"version":"0.20.0-rc.1"}"#, &current).is_err());
        assert!(newer(br#"{"version":"0.20.0+evil"}"#, &current).is_err());
        assert!(newer(b"not json", &current).is_err());
    }

    #[test]
    fn the_apk_matches_the_release_and_the_architecture() {
        let offer = Offer { version: version("0.20.0") };
        assert_eq!(apk_url(&offer, "aarch64").unwrap().as_str(), "https://github.com/MarcDownHQ/nightglass/releases/download/v0.20.0/nightglass-aarch64.apk");
        assert_eq!(apk_url(&offer, "armv7").unwrap().as_str(), "https://github.com/MarcDownHQ/nightglass/releases/download/v0.20.0/nightglass-armv7.apk");
        assert!(apk_url(&offer, "../x86_64").is_err());
    }
}
