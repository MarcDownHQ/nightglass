use std::path::Path;
use std::{fs, io};

use tauri::{Manager, Wry};

pub const PREVIOUS: &str = "com.marcdownhq.nightglass";
pub const CURRENT: &str = "dev.marcdown.nightglass";

pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("migration")
        .setup(|app, _| {
            let paths = app.path();
            for dir in [paths.app_data_dir()?, paths.app_local_data_dir()?, paths.app_config_dir()?, paths.app_cache_dir()?] {
                migrate(&dir)?;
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
