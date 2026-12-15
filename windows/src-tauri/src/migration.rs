use std::path::Path;
use std::{fs, io};

use tauri::{Manager, Wry};

pub const PREVIOUS: &str = "com.marcdownhq.nightglass";
pub const CURRENT: &str = "dev.marcdown.nightglass";

pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("migration")
        .setup(|app, _| {
            let paths = app.path();
            for dir in [paths.app_data_dir()?, paths.app_local_data_dir()?, paths.app_config_dir()?] {
                migrate(&dir)?;
            }
            if let Ok(cache) = paths.app_cache_dir() {
                let _ = migrate(&cache);
            }
            #[cfg(target_os = "macos")]
            migrate(&paths.home_dir()?.join("Library/WebKit").join(CURRENT))?;
            Ok(())
        })
        .build()
}

fn migrate(dir: &Path) -> io::Result<()> {
    if !dir.ends_with(CURRENT) || dir.try_exists()? {
        return Ok(());
    }
    let previous = dir.with_file_name(PREVIOUS);
    if previous.try_exists()? && previous.symlink_metadata()?.is_dir() {
        fs::rename(previous, dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_the_whole_profile_once_and_never_merges_two_installations() {
        let temp = tempfile::tempdir().unwrap();
        let old = temp.path().join(PREVIOUS);
        let new = temp.path().join(CURRENT);
        migrate(&new).unwrap();
        assert!(!new.exists());
        for file in ["sources.bin", "plugins/test.wasm", "plugin-data/test.json", "WebView/settings"] {
            let path = old.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        migrate(&new).unwrap();
        assert!(!old.exists());
        fs::create_dir(&old).unwrap();
        fs::write(old.join("sources.bin"), b"older").unwrap();
        migrate(&new).unwrap();
        for file in ["sources.bin", "plugins/test.wasm", "plugin-data/test.json", "WebView/settings"] {
            assert_eq!(fs::read_to_string(new.join(file)).unwrap(), file);
        }
        assert_eq!(fs::read(old.join("sources.bin")).unwrap(), b"older");
    }
}
