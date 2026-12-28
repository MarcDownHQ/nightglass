//! Sources hold provider passwords: the whole list lives in one file encrypted for the current user
//! (DPAPI on Windows; with a key kept in the login keychain on macOS, in the desktop's keyring on Linux), never in
//! plain text.

use std::path::{Path, PathBuf};

use nightglass_core::Source;
use tauri::{AppHandle, Manager};
#[cfg(windows)]
use windows_sys::Win32::Foundation::LocalFree;
#[cfg(windows)]
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// NG_KEYCHAIN_ACCOUNT selects the source filename only.
pub fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let account = std::env::var("NG_KEYCHAIN_ACCOUNT").unwrap_or_else(|_| "sources".into());
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    #[cfg(target_os = "android")]
    sandbox::set_dir(&dir);
    Ok(dir.join(format!("{account}.bin")))
}

/// Without the key (keyring locked or not running yet), fails and leaves the file alone; a file the key cannot open
/// is moved aside.
pub fn load(path: &Path) -> Result<Vec<Source>, String> {
    let Ok(sealed) = std::fs::read(path) else { return Ok(Vec::new()) };
    key_ready()?;
    let error = match protect(sealed, false).map(|json| serde_json::from_slice(&json)) {
        Ok(Ok(sources)) => return Ok(sources),
        Ok(Err(e)) => e.to_string(),
        Err(e) => e,
    };
    let aside = path.with_extension(format!("unreadable-{}.bin", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())));
    log::error!("{}: {error}, kept as {}", path.display(), aside.display());
    if let Err(e) = std::fs::rename(path, &aside) {
        log::error!("{}: {e}", aside.display());
    }
    Ok(Vec::new())
}

#[cfg(windows)]
fn key_ready() -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
use keychain::ready as key_ready;

pub fn save(path: &Path, sources: &[Source]) -> Result<(), String> {
    let json = serde_json::to_vec(sources).map_err(|e| e.to_string())?;
    let sealed = protect(json, true)?;
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    // Write then rename, so a crash never leaves half a file.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Encrypts (or decrypts) `data` so that only the current user can read it.
#[cfg(windows)]
pub fn protect(data: Vec<u8>, encrypt: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let null = std::ptr::null();
    let ok = unsafe {
        if encrypt {
            CryptProtectData(&input, null as _, null as _, null, null as _, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), null as _, null, null as _, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        }
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let out = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe { LocalFree(output.pbData as _) };
    Ok(out)
}

#[cfg(unix)]
pub use keychain::protect;

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn keychain_prepare(interactive: bool) -> Result<Option<&'static str>, String> {
    #[cfg(debug_assertions)]
    {
        let _ = interactive;
        Ok(None)
    }
    #[cfg(not(debug_assertions))]
    tauri::async_runtime::spawn_blocking(move || keychain::prepare(interactive)).await.map_err(|e| e.to_string())?
}

#[cfg(unix)]
mod keychain {
    use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
    use ring::rand::{SecureRandom, SystemRandom};
    use std::sync::{Mutex, OnceLock, PoisonError};
    #[cfg(any(target_os = "ios", all(target_os = "macos", not(debug_assertions))))]
    use security_framework::passwords::{get_generic_password, set_generic_password};

    #[cfg(target_os = "ios")]
    const SERVICE: &str = "dev.marcdown.nightglass";
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    use crate::migration::CURRENT as SERVICE;
    #[cfg(any(target_os = "ios", all(target_os = "macos", not(debug_assertions))))]
    const ACCOUNT: &str = "data-key";

    /// Read once per launch: each keychain read may ask the user.
    static KEY: OnceLock<Vec<u8>> = OnceLock::new();
    static READING: Mutex<()> = Mutex::new(());

    pub fn ready() -> Result<(), String> {
        key().map(|_| ())
    }

    fn key() -> Result<LessSafeKey, String> {
        let bytes = read_once(&KEY, &READING, stored_key)?;
        let key = UnboundKey::new(&CHACHA20_POLY1305, bytes).map_err(|_| "Bad data key".to_string())?;
        Ok(LessSafeKey::new(key))
    }

    /// One caller at a time: on a first launch the sources and their catalogue are saved together, and each would make
    /// a key. The one kept here could then differ from the one stored, and nothing would open at the next launch.
    fn read_once<'a>(key: &'a OnceLock<Vec<u8>>, reading: &Mutex<()>, stored: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<&'a Vec<u8>, String> {
        if let Some(bytes) = key.get() {
            return Ok(bytes);
        }
        let _reading = reading.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(bytes) = key.get() {
            return Ok(bytes);
        }
        let bytes = stored()?;
        Ok(key.get_or_init(|| bytes))
    }

    fn new_key() -> Result<Vec<u8>, String> {
        let mut bytes = vec![0; 32];
        SystemRandom::new().fill(&mut bytes).map_err(|_| "No randomness".to_string())?;
        Ok(bytes)
    }

    #[cfg(target_os = "ios")]
    fn stored_key() -> Result<Vec<u8>, String> {
        const NOT_FOUND: i32 = -25300;
        match get_generic_password(SERVICE, ACCOUNT) {
            Ok(bytes) => Ok(bytes),
            Err(e) if e.code() == NOT_FOUND => {
                let bytes = new_key()?;
                set_generic_password(SERVICE, ACCOUNT, &bytes).map_err(|e| format!("Keychain: {e}"))?;
                Ok(bytes)
            }
            Err(e) => Err(format!("Keychain: {e}")),
        }
    }

    #[cfg(any(all(test, desktop), all(target_os = "macos", not(debug_assertions))))]
    fn lookup_key(
        read: impl Fn(&str) -> Result<Vec<u8>, i32>,
        save: impl FnOnce(&[u8]) -> Result<(), i32>,
    ) -> Result<Option<Vec<u8>>, (&'static str, i32)> {
        const NOT_FOUND: i32 = -25300;
        for service in [SERVICE, crate::migration::PREVIOUS] {
            match read(service) {
                Ok(bytes) => {
                    if service != SERVICE {
                        save(&bytes).map_err(|code| (SERVICE, code))?;
                    }
                    return Ok(Some(bytes));
                }
                Err(NOT_FOUND) => continue,
                Err(code) => return Err((service, code)),
            }
        }
        Ok(None)
    }

    #[cfg(all(target_os = "macos", not(debug_assertions)))]
    fn existing_key() -> Result<Option<Vec<u8>>, (&'static str, security_framework::base::Error)> {
        lookup_key(
            |service| get_generic_password(service, ACCOUNT).map_err(|e| e.code()),
            |bytes| set_generic_password(SERVICE, ACCOUNT, bytes).map_err(|e| e.code()),
        ).map_err(|(service, code)| (service, security_framework::base::Error::from_code(code)))
    }

    #[cfg(all(target_os = "macos", not(debug_assertions)))]
    pub fn prepare(interactive: bool) -> Result<Option<&'static str>, String> {
        use security_framework::os::macos::keychain::SecKeychain;

        const INTERACTION_NOT_ALLOWED: i32 = -25308;
        const AUTH_FAILED: i32 = -25293;

        if KEY.get().is_some() {
            return Ok(None);
        }
        // This switch is process-wide. Restore it before returning to the startup dialog.
        let _guard = if !interactive && SecKeychain::user_interaction_allowed().map_err(|e| e.to_string())? {
            Some(SecKeychain::disable_user_interaction().map_err(|e| e.to_string())?)
        } else {
            None
        };
        match existing_key() {
            Ok(Some(bytes)) => {
                KEY.get_or_init(|| bytes);
                Ok(None)
            }
            Ok(None) => Ok(None),
            Err((service, e)) if !interactive && matches!(e.code(), INTERACTION_NOT_ALLOWED | AUTH_FAILED) => Ok(Some(service)),
            Err((_, e)) => Err(format!("Keychain: {e}")),
        }
    }

    #[cfg(all(target_os = "macos", not(debug_assertions)))]
    fn stored_key() -> Result<Vec<u8>, String> {
        if let Some(bytes) = existing_key().map_err(|(_, e)| format!("Keychain: {e}"))? {
            return Ok(bytes);
        }
        let bytes = new_key()?;
        set_generic_password(SERVICE, ACCOUNT, &bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    /// Dev builds: every rebuild is a new unsigned binary to the keychain, which would ask for the password each
    /// time; the key lives instead in a file only the user can read, apart from a release build's data.
    #[cfg(all(target_os = "macos", debug_assertions))]
    fn stored_key() -> Result<Vec<u8>, String> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let home = std::env::var("HOME").map_err(|e| e.to_string())?;
        let path = std::path::Path::new(&home).join("Library/Application Support").join(SERVICE).join("dev-data-key");
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let bytes = new_key()?;
        std::fs::create_dir_all(path.parent().expect("key dir")).map_err(|e| e.to_string())?;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    #[cfg(all(target_os = "linux", test))]
    fn stored_key() -> Result<Vec<u8>, String> {
        new_key()
    }

    #[cfg(all(target_os = "linux", not(test)))]
    fn stored_key() -> Result<Vec<u8>, String> {
        secret_service_key()
    }

    /// The user's data key in the desktop's keyring (Secret Service: GNOME Keyring, KWallet…), made on first use.
    /// Any other error (no keyring running, access denied…) fails rather than replace it.
    #[cfg(target_os = "linux")]
    fn secret_service_key() -> Result<Vec<u8>, String> {
        let account = if cfg!(debug_assertions) { "dev-data-key" } else { "data-key" };
        let entry = keyring::Entry::new(SERVICE, account).map_err(|e| format!("Keyring: {e}"))?;
        match entry.get_secret() {
            Ok(bytes) => Ok(bytes),
            Err(keyring::Error::NoEntry) => {
                let previous = keyring::Entry::new(crate::migration::PREVIOUS, account).map_err(|e| format!("Keyring: {e}"))?;
                let bytes = match previous.get_secret() {
                    Ok(bytes) => bytes,
                    Err(keyring::Error::NoEntry) => new_key()?,
                    Err(e) => return Err(format!("Keyring: {e}")),
                };
                entry.set_secret(&bytes).map_err(|e| format!("Keyring: {e}"))?;
                Ok(bytes)
            }
            Err(e) => Err(format!("Keyring: {e}")),
        }
    }

    #[cfg(all(target_os = "linux", test))]
    #[test]
    #[ignore = "run with scripts/test-keyring.sh"]
    fn isolated_secret_service() {
        for (name, value) in [
            ("HOME", "/tmp/nightglass/home"),
            ("XDG_DATA_HOME", "/tmp/nightglass/data"),
            ("XDG_CONFIG_HOME", "/tmp/nightglass/config"),
            ("XDG_CACHE_HOME", "/tmp/nightglass/cache"),
            ("XDG_STATE_HOME", "/tmp/nightglass/state"),
            ("XDG_RUNTIME_DIR", "/tmp/nightglass/run"),
            ("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/tmp/nightglass/run/no-system"),
            ("GNOME_KEYRING_CONTROL", "/tmp/nightglass/run/keyring"),
        ] {
            assert!(std::env::var(name).as_deref() == Ok(value), "Expected sandbox {name}");
        }
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap();
        assert!(address.split(',').next() == Some("unix:path=/tmp/nightglass/run/bus") && !address.contains(';'));
        assert!(!std::path::Path::new("/home").exists());
        assert!(!std::path::Path::new("/run/user").exists());
        assert!(std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none());
        let account = if cfg!(debug_assertions) { "dev-data-key" } else { "data-key" };
        let old = keyring::Entry::new(crate::migration::PREVIOUS, account).unwrap();
        let current = keyring::Entry::new(SERVICE, account).unwrap();
        let first = secret_service_key().unwrap();
        assert_eq!(first.len(), 32);
        old.set_secret(&new_key().unwrap()).unwrap();
        assert!(first == secret_service_key().unwrap());
        current.delete_credential().unwrap();
        let migrated = secret_service_key().unwrap();
        assert!(migrated == old.get_secret().unwrap());
        assert!(migrated == current.get_secret().unwrap());
    }

    /// Android: the key in a file of the app's private storage, made on first use.
    #[cfg(target_os = "android")]
    fn stored_key() -> Result<Vec<u8>, String> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let dir = super::sandbox::dir().ok_or("No data folder")?;
        let path = dir.join("data-key");
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let bytes = new_key()?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    /// Encrypts (or decrypts) `data` so that only the current user can read it: a random nonce, then the sealed data.
    /// In place: a catalogue runs to 100 MB, and a television has no room for copies.
    pub fn protect(mut data: Vec<u8>, encrypt: bool) -> Result<Vec<u8>, String> {
        let key = key()?;
        if encrypt {
            let mut nonce = [0; NONCE_LEN];
            SystemRandom::new().fill(&mut nonce).map_err(|_| "No randomness".to_string())?;
            data.splice(0..0, nonce);
            let tag = key.seal_in_place_separate_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut data[NONCE_LEN..]).map_err(|_| "Encryption failed".to_string())?;
            data.extend_from_slice(tag.as_ref());
            return Ok(data);
        }
        if data.len() < NONCE_LEN {
            return Err("Truncated data".into());
        }
        let (nonce, sealed) = data.split_at_mut(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| "Bad nonce".to_string())?;
        let plain = key.open_in_place(nonce, Aad::empty(), sealed).map_err(|_| "Decryption failed".to_string())?.len();
        data.truncate(NONCE_LEN + plain);
        data.drain(..NONCE_LEN);
        Ok(data)
    }

    #[cfg(test)]
    mod first_key_tests {
        use super::{Mutex, OnceLock, new_key, read_once};

        #[test]
        fn callers_at_the_same_time_all_get_the_key_that_is_stored() {
            let (key, reading, store) = (OnceLock::new(), Mutex::new(()), Mutex::new(None::<Vec<u8>>));
            let start = std::sync::Barrier::new(4);
            let read_or_make = || {
                let found = store.lock().unwrap().clone();
                if let Some(bytes) = found {
                    return Ok(bytes);
                }
                // Long enough for every caller to find the store empty.
                std::thread::sleep(std::time::Duration::from_millis(50));
                let bytes = new_key()?;
                *store.lock().unwrap() = Some(bytes.clone());
                Ok(bytes)
            };
            let used: Vec<Vec<u8>> = std::thread::scope(|scope| {
                let callers: Vec<_> = (0..4)
                    .map(|_| {
                        scope.spawn(|| {
                            start.wait();
                            read_once(&key, &reading, read_or_make).unwrap().clone()
                        })
                    })
                    .collect();
                callers.into_iter().map(|caller| caller.join().unwrap()).collect()
            });
            let stored = store.into_inner().unwrap().unwrap();
            assert!(used.iter().all(|bytes| *bytes == stored));
        }

        #[test]
        fn a_failed_read_is_tried_again() {
            let (key, reading) = (OnceLock::new(), Mutex::new(()));
            assert!(read_once(&key, &reading, || Err("locked".into())).is_err());
            assert_eq!(read_once(&key, &reading, || Ok(vec![1])).unwrap(), &[1]);
        }
    }

    #[cfg(all(test, desktop))]
    mod lookup_tests {
        use super::{SERVICE, lookup_key};
        use crate::migration::PREVIOUS;

        const MISSING: i32 = -25300;
        const BLOCKED: i32 = -25308;

        #[test]
        fn current_key_never_reads_or_overwrites_the_previous_entry() {
            for result in [Ok(vec![1]), Err(BLOCKED)] {
                let key = lookup_key(|name| {
                    assert_eq!(name, SERVICE);
                    result.clone()
                }, |_| panic!("unexpected write"));
                assert_eq!(key, result.map(Some).map_err(|code| (SERVICE, code)));
            }
        }

        #[test]
        fn only_a_readable_previous_key_is_copied() {
            for result in [Ok(vec![2]), Err(BLOCKED), Err(MISSING)] {
                let mut saved = None;
                let key = lookup_key(
                    |name| if name == PREVIOUS { result.clone() } else { Err(MISSING) },
                    |bytes| {
                        saved = Some(bytes.to_vec());
                        Ok(())
                    },
                );
                assert_eq!(saved, result.clone().ok());
                assert_eq!(key, match result {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(MISSING) => Ok(None),
                    Err(code) => Err((PREVIOUS, code)),
                });
            }
        }

        #[test]
        fn failed_migration_reports_the_destination() {
            let key = lookup_key(|name| if name == SERVICE { Err(MISSING) } else { Ok(vec![3]) }, |_| Err(BLOCKED));
            assert_eq!(key, Err((SERVICE, BLOCKED)));
        }
    }
}

/// Android: no keychain a plain app can use without a UI; the data key sits in the app's private storage (readable
/// by this app only), and the file it seals is useless without it, e.g. in a backup of the sources file alone.
#[cfg(target_os = "android")]
mod sandbox {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

    pub fn set_dir(dir: &Path) {
        *DIR.lock().expect("dir lock") = Some(dir.to_path_buf());
    }

    pub fn dir() -> Option<PathBuf> {
        DIR.lock().expect("dir lock").clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_encrypted() {
        let path = std::env::temp_dir().join(format!("nightglass-test-{}.bin", std::process::id()));
        let config = [("server", "http://panel.test"), ("username", "u"), ("password", "s3cret")].map(|(k, v)| (k.to_string(), v.to_string()));
        let sources = vec![Source::new("Panel", "xtream", config.into())];
        save(&path, &sources).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"s3cret"));
        assert_eq!(load(&path).unwrap(), sources);
        std::fs::remove_file(path).unwrap();
    }
}
