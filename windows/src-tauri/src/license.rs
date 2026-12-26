use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const WEEK: i64 = 7 * 86400;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Trial,
    Owned,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Token {
    v: u8,
    pub kind: Kind,
    device: String,
    at: i64,
    started: Option<i64>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Available,
    Trial,
    Expired,
    Owned,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    token: Option<String>,
    #[serde(default)]
    seen: i64,
}

/// What the licence server last said about this device. The file can be edited or removed, the signed token in it cannot.
pub struct License {
    path: PathBuf,
    device: String,
    public: Vec<u8>,
    saved: Saved,
    token: Option<Token>,
    base: i64,
    since: Instant,
    offset: i64,
}

fn read(public: &[u8], device: &str, raw: &str) -> Option<Token> {
    let (body, signature) = raw.split_once('.')?;
    let signature = BASE64.decode(signature).ok()?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, public).verify(body.as_bytes(), &signature).ok()?;
    let token: Token = serde_json::from_slice(&BASE64.decode(body).ok()?).ok()?;
    let complete = token.kind == Kind::Owned || token.started.is_some();
    (token.v == 1 && token.device == device && complete).then_some(token)
}

impl License {
    pub fn load(path: PathBuf, device: String, public: Vec<u8>, wall: i64) -> Self {
        let mut saved: Saved = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let token = saved.token.as_deref().and_then(|raw| read(&public, &device, raw));
        if token.is_none() {
            saved.token = None;
        }
        let base = wall.max(saved.seen).max(token.as_ref().map_or(0, |t| t.at));
        Self { path, device, public, saved, token, base, since: Instant::now(), offset: 0 }
    }

    /// Never behind what this device or the server has already seen, so setting the clock back gains nothing.
    pub fn now(&self, wall: i64) -> i64 {
        (wall + self.offset).max(self.base + self.since.elapsed().as_secs() as i64)
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    pub fn raw(&self) -> Option<&str> {
        self.saved.token.as_deref()
    }

    pub fn accept(&mut self, raw: &str, wall: i64) -> bool {
        let Some(token) = read(&self.public, &self.device, raw) else { return false };
        let at = token.at;
        self.saved.token = Some(raw.into());
        self.token = Some(token);
        self.correct(at, wall);
        true
    }

    /// Whether this clock is behind a time already seen: either it was ahead then, or it was set back since.
    pub fn behind(&self, wall: i64) -> bool {
        self.saved.seen > wall + self.offset + 600
    }

    pub fn correct(&mut self, at: i64, wall: i64) {
        (self.base, self.since, self.offset) = (at, Instant::now(), at - wall);
        self.saved.seen = at;
        self.store();
    }

    pub fn clear(&mut self) {
        self.token = None;
        self.saved.token = None;
        self.store();
    }

    pub fn mark(&mut self, wall: i64) {
        let now = self.now(wall);
        if now >= self.saved.seen + 600 {
            self.saved.seen = now;
            self.store();
        }
    }

    fn store(&self) {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let next = self.path.with_extension("tmp");
            std::fs::write(&next, serde_json::to_vec(&self.saved)?)?;
            std::fs::rename(&next, &self.path)
        };
        if let Err(e) = write() {
            log::warn!("licence file: {e}");
        }
    }

    pub fn ends(&self) -> Option<i64> {
        self.token.as_ref()?.started.map(|started| started + WEEK)
    }

    pub fn access(&self, wall: i64) -> Access {
        match (&self.token, self.ends()) {
            (None, _) => Access::Available,
            (Some(token), _) if token.kind == Kind::Owned => Access::Owned,
            (_, Some(ends)) if self.now(wall) < ends => Access::Trial,
            _ => Access::Expired,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Unreachable,
    Refused(u16, String),
}

pub struct Api {
    base: String,
}

impl Api {
    pub fn new(base: &str) -> Self {
        Self { base: base.into() }
    }

    pub fn page(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value, Failure> {
        let unreachable = |_| Failure::Unreachable;
        let client = reqwest::Client::builder().referer(false).timeout(Duration::from_secs(15)).build().map_err(unreachable)?;
        let request = client.post(format!("{}/api/{path}", self.base)).header("Content-Type", "application/json").body(body.to_string());
        let mut response = request.send().await.map_err(unreachable)?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > 16384 {
                return Err(Failure::Unreachable);
            }
        }
        let reply: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Unreachable)?;
        match status {
            200 | 202 => Ok(reply),
            403 | 404 | 409 | 410 => Err(Failure::Refused(status, reply["error"].as_str().unwrap_or_default().into())),
            _ => Err(Failure::Unreachable),
        }
    }
}

static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Android has no file locks in std, nor a second process of the app to keep out.
fn held(lock: std::io::Result<()>) -> std::io::Result<()> {
    lock.or_else(|e| if e.kind() == std::io::ErrorKind::Unsupported { Ok(()) } else { Err(e) })
}

fn installation_id(dir: &std::path::Path) -> std::io::Result<uuid::Uuid> {
    use std::io::{ErrorKind, Write};
    use uuid::{Uuid, Variant, Version};

    let path = dir.join("device-id");
    let stored = || match std::fs::read(&path) {
        Ok(bytes) => Ok(std::str::from_utf8(&bytes).ok().and_then(|text| Uuid::try_parse(text).ok())
            .filter(|id| id.get_variant() == Variant::RFC4122 && id.get_version() == Some(Version::Random))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    if let Some(id) = stored()? {
        return Ok(id);
    }
    std::fs::create_dir_all(dir)?;
    let lock = std::fs::File::options().write(true).create(true).truncate(false).open(dir.join("device-id.lock"))?;
    let _start = STARTING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    held(lock.lock())?;
    if let Some(id) = stored()? {
        return Ok(id);
    }
    let id = Uuid::new_v4();
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    write!(file, "{id}")?;
    file.persist(&path)?;
    Ok(id)
}

pub fn installation_hash(dir: &std::path::Path) -> String {
    use sha2::{Digest, Sha256};

    let id = installation_id(dir).unwrap_or_else(|e| {
        log::warn!("installation id: {e}");
        uuid::Uuid::new_v4()
    });
    Sha256::digest(format!("nightglass-device:{id}")).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const NOW: i64 = 1_800_000_000;

    fn keys() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
    }

    fn sign(payload: Value) -> String {
        let body = BASE64.encode(payload.to_string());
        let signature = BASE64.encode(keys().sign(body.as_bytes()));
        format!("{body}.{signature}")
    }

    fn trial(started: i64, at: i64) -> String {
        sign(json!({ "v": 1, "kind": "trial", "device": "here", "started": started, "at": at }))
    }

    fn open(dir: &tempfile::TempDir, wall: i64) -> License {
        License::load(dir.path().join("deep/access.json"), "here".into(), keys().public_key().as_ref().to_vec(), wall)
    }

    #[test]
    fn a_trial_lasts_seven_days_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut license = open(&dir, NOW);
        assert_eq!(license.access(NOW), Access::Available);
        assert!(license.accept(&trial(NOW, NOW), NOW));
        assert_eq!(license.ends(), Some(NOW + WEEK));
        assert_eq!(license.access(NOW + WEEK - 1), Access::Trial);
        assert_eq!(open(&dir, NOW + 60).access(NOW + 60), Access::Trial);
        assert_eq!(open(&dir, NOW + WEEK).access(NOW + WEEK), Access::Expired);
    }

    #[test]
    fn setting_the_clock_back_does_not_extend_the_trial() {
        let dir = tempfile::tempdir().unwrap();
        let mut license = open(&dir, NOW);
        license.accept(&trial(NOW, NOW), NOW);
        license.mark(NOW + WEEK + 5);
        assert_eq!(open(&dir, NOW).access(NOW), Access::Expired);
        std::fs::write(dir.path().join("deep/access.json"), json!({ "token": trial(NOW, NOW + WEEK) }).to_string()).unwrap();
        assert_eq!(open(&dir, NOW).access(NOW), Access::Expired);
    }

    #[test]
    fn a_clock_that_runs_ahead_is_corrected_by_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let mut license = open(&dir, NOW + 30 * 86400);
        license.accept(&trial(NOW, NOW + 60), NOW + 30 * 86400);
        assert_eq!(license.access(NOW + 30 * 86400), Access::Trial);
        assert_eq!(license.access(NOW + 38 * 86400), Access::Expired);
    }

    #[test]
    fn a_clock_that_was_ahead_is_corrected_without_a_token() {
        let dir = tempfile::tempdir().unwrap();
        open(&dir, NOW).mark(NOW + 30 * 86400);
        let mut license = open(&dir, NOW + 60);
        assert!(license.now(NOW + 60) >= NOW + 30 * 86400);
        assert!(license.behind(NOW + 60));
        license.correct(NOW + 61, NOW + 60);
        assert!(!license.behind(NOW + 60));
        let reopened = open(&dir, NOW + 90);
        assert!(!reopened.behind(NOW + 90));
        assert_eq!(reopened.now(NOW + 90), NOW + 90);
    }

    #[test]
    fn a_clock_wrong_since_the_first_launch_is_corrected_without_a_token() {
        for wrong in [NOW - 30 * 86400, NOW + 30 * 86400] {
            let dir = tempfile::tempdir().unwrap();
            let mut license = open(&dir, wrong);
            assert!(!license.behind(wrong));
            license.correct(NOW, wrong);
            assert_eq!(license.now(wrong), NOW);
            assert_eq!(license.now(wrong + 60), NOW + 60);
        }
    }

    #[test]
    fn edited_foreign_and_incomplete_tokens_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let mut license = open(&dir, NOW);
        let genuine = trial(NOW, NOW);
        let (body, signature) = genuine.split_once('.').unwrap();
        let longer = BASE64.encode(json!({ "v": 1, "kind": "owned", "device": "here", "at": NOW }).to_string());
        for bad in [
            format!("{longer}.{signature}"),
            body.into(),
            format!("{body}.??"),
            sign(json!({ "v": 1, "kind": "owned", "device": "elsewhere", "at": NOW })),
            sign(json!({ "v": 2, "kind": "owned", "device": "here", "at": NOW })),
            sign(json!({ "v": 1, "kind": "trial", "device": "here", "at": NOW })),
            sign(json!("text")),
        ] {
            assert!(!license.accept(&bad, NOW), "{bad}");
            std::fs::create_dir_all(dir.path().join("deep")).unwrap();
            std::fs::write(dir.path().join("deep/access.json"), json!({ "token": bad, "seen": 0 }).to_string()).unwrap();
            let loaded = open(&dir, NOW);
            assert_eq!((loaded.access(NOW), loaded.raw()), (Access::Available, None));
        }
    }

    #[test]
    fn a_purchase_does_not_expire_and_can_be_withdrawn() {
        let dir = tempfile::tempdir().unwrap();
        let mut license = open(&dir, NOW);
        assert!(license.accept(&sign(json!({ "v": 1, "kind": "owned", "device": "here", "license": "x", "at": NOW })), NOW));
        assert_eq!(open(&dir, NOW + 99 * WEEK).access(NOW + 99 * WEEK), Access::Owned);
        assert_eq!(license.device(), "here");
        license.clear();
        assert_eq!(open(&dir, NOW).access(NOW), Access::Available);
    }

    #[test]
    fn an_unwritable_folder_keeps_the_licence_for_this_run() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("deep"), "a file").unwrap();
        let mut license = open(&dir, NOW);
        assert!(license.accept(&trial(NOW, NOW), NOW));
        assert_eq!(license.access(NOW), Access::Trial);
    }

    #[test]
    fn only_a_hash_of_the_installation_id_leaves_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let hash = installation_hash(dir.path());
        let id = std::fs::read_to_string(dir.path().join("device-id")).unwrap();
        assert_eq!(uuid::Uuid::parse_str(&id).unwrap().get_version(), Some(uuid::Version::Random));
        assert_eq!(hash, installation_hash(dir.path()));
        assert_eq!(hash.len(), 64);
        assert!(!hash.contains(&id));
    }

    #[test]
    fn erasing_installation_data_allows_another_trial_but_cannot_reuse_an_old_token() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("playback-access");
        let load = || License::load(data.join("access.json"), installation_hash(&data), keys().public_key().as_ref().to_vec(), NOW);
        let mut first = load();
        let raw = sign(json!({ "v": 1, "kind": "owned", "device": first.device(), "at": NOW }));
        assert!(first.accept(&raw, NOW));
        assert_eq!(load().access(NOW), Access::Owned);
        std::fs::remove_dir_all(&data).unwrap();
        let mut next = load();
        assert_ne!(first.device(), next.device());
        assert!(!next.accept(&raw, NOW));
        assert_eq!(next.access(NOW), Access::Available);
        let trial = sign(json!({ "v": 1, "kind": "trial", "device": next.device(), "started": NOW, "at": NOW }));
        assert!(next.accept(&trial, NOW));
        assert_eq!(load().access(NOW), Access::Trial);
    }

    #[test]
    fn existing_random_ids_survive_an_upgrade_and_damaged_ids_are_replaced() {
        use sha2::{Digest, Sha256};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device-id");
        let id = uuid::Uuid::new_v4();
        std::fs::write(&path, id.to_string()).unwrap();
        let expected = format!("{:x}", Sha256::digest(format!("nightglass-device:{id}")));
        assert_eq!(installation_hash(dir.path()), expected);
        for bad in ["", "broken", "00000000-0000-0000-0000-000000000000"] {
            std::fs::write(&path, bad).unwrap();
            let hash = installation_hash(dir.path());
            assert_ne!(hash, expected);
            assert_ne!(std::fs::read_to_string(&path).unwrap(), bad);
            assert_eq!(hash, installation_hash(dir.path()));
        }
        let blocked = dir.path().join("device-id");
        assert_ne!(installation_hash(&blocked), installation_hash(&blocked));
    }

    #[test]
    fn read_errors_leave_the_existing_id_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device-id");
        std::fs::create_dir(&path).unwrap();
        assert!(installation_id(dir.path()).is_err());
        assert!(path.is_dir());
        assert!(!dir.path().join("device-id.lock").exists());
    }

    #[test]
    fn a_system_without_file_locks_still_keeps_its_id() {
        use std::io::{Error, ErrorKind};
        assert!(held(Err(Error::from(ErrorKind::Unsupported))).is_ok());
        assert!(held(Err(Error::from(ErrorKind::PermissionDenied))).is_err());
        assert!(held(Ok(())).is_ok());
    }

    #[test]
    fn simultaneous_starts_use_one_installation_id_even_after_corruption() {
        for damaged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            if damaged {
                std::fs::write(dir.path().join("device-id"), "damaged").unwrap();
            }
            let ready = std::sync::Barrier::new(8);
            std::thread::scope(|scope| {
                let starts: Vec<_> = (0..8).map(|_| scope.spawn(|| {
                    ready.wait();
                    installation_hash(dir.path())
                })).collect();
                for start in starts {
                    assert_eq!(start.join().unwrap(), installation_hash(dir.path()));
                }
            });
        }
    }

    async fn answering(status: u16, body: String) -> Api {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Api::new(&format!("http://{}", listener.local_addr().unwrap()));
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 2048];
            let read = socket.read(&mut request).await.unwrap();
            assert!(request[..read].starts_with(b"POST /api/trial "));
            let _ = socket.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        });
        api
    }

    #[tokio::test]
    async fn a_refusal_is_told_apart_from_an_outage() {
        let send = async |status, body: &str| answering(status, body.into()).await.post("trial", json!({})).await;
        assert_eq!(send(200, r#"{"token":"t"}"#).await.unwrap()["token"], "t");
        assert_eq!(send(403, r#"{"error":"revoked"}"#).await, Err(Failure::Refused(403, "revoked".into())));
        assert_eq!(send(503, r#"{"error":"unavailable"}"#).await, Err(Failure::Unreachable));
        assert_eq!(send(200, "<html>").await, Err(Failure::Unreachable));
        assert_eq!(send(200, &format!("\"{}\"", "x".repeat(20000))).await, Err(Failure::Unreachable));
        assert_eq!(Api::new("http://127.0.0.1:1").post("trial", json!({})).await, Err(Failure::Unreachable));
        assert_eq!(Api::new("https://x.invalid").page("/buy"), "https://x.invalid/buy");
    }
}
