//! Logos and posters, which the page asks for at `artwork://localhost/<address>`: fetched few at a time, kept encrypted
//! between launches, and not asked for again soon after they were missing. Their file names say nothing of their address.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use nightglass_core::{Http, IptvError, lock};
use sha2::{Digest, Sha256};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager, UriSchemeContext, UriSchemeResponder, Wry};
use tokio::sync::OnceCell;
use url::Url;

use crate::sources::protect;

pub const SCHEME: &str = "artwork";
/// Of one picture.
const LARGEST: usize = 8 << 20;
/// Of all those kept.
const KEPT: u64 = if cfg!(mobile) { 100 << 20 } else { 200 << 20 };
/// Pictures written between two looks at the space they take.
const LOOK: usize = 100;
const DAY: Duration = Duration::from_secs(24 * 3_600);
const FRESH: Duration = Duration::from_secs(30 * 24 * 3_600);
/// Android's WebView holds a thread for each answer it waits for.
const PATIENCE: Duration = Duration::from_secs(if cfg!(target_os = "android") { 5 } else { 30 });

#[derive(Clone, Debug, PartialEq)]
struct Picture {
    /// Empty when the server has none.
    kind: &'static str,
    data: Vec<u8>,
}

const KINDS: [&str; 9] = ["", "image/png", "image/jpeg", "image/gif", "image/webp", "image/avif", "image/bmp", "image/x-icon", "image/svg+xml"];

impl Picture {
    fn missing() -> Self {
        Picture { kind: "", data: Vec::new() }
    }

    fn of(data: Vec<u8>) -> Option<Self> {
        let starts = |mark: &[u8]| data.starts_with(mark);
        let text = || {
            let start = String::from_utf8_lossy(&data[..data.len().min(1_024)]).to_ascii_lowercase();
            let start = start.trim_start_matches('\u{feff}').trim_start();
            start.starts_with("<svg") || ((start.starts_with("<?xml") || start.starts_with("<!--") || start.starts_with("<!doctype svg")) && start.contains("<svg"))
        };
        let kind = if starts(b"\x89PNG") {
            "image/png"
        } else if starts(b"\xff\xd8\xff") {
            "image/jpeg"
        } else if starts(b"GIF8") {
            "image/gif"
        } else if starts(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else if data.get(4..8) == Some(b"ftyp") {
            "image/avif"
        } else if starts(b"BM") {
            "image/bmp"
        } else if starts(b"\0\0\x01\0") {
            "image/x-icon"
        } else if text() {
            "image/svg+xml"
        } else {
            return None;
        };
        Some(Picture { kind, data })
    }

    fn sealed(&self) -> Result<Vec<u8>, String> {
        let mut plain = Vec::with_capacity(self.data.len() + 64);
        plain.push(KINDS.iter().position(|kind| *kind == self.kind).unwrap_or(0) as u8);
        plain.extend_from_slice(&self.data);
        protect(plain, true)
    }

    fn open(sealed: Vec<u8>) -> Option<Self> {
        let mut data = protect(sealed, false).ok()?;
        let kind = KINDS.get(*data.first()? as usize)?;
        data.drain(..1);
        Some(Picture { kind, data })
    }
}

/// How long after `e` the picture is asked for again.
fn pause(e: &IptvError) -> Duration {
    match e {
        IptvError::Http(500..) | IptvError::Network(_) => Duration::from_secs(60),
        IptvError::Http(_) => Duration::from_secs(3_600),
        _ => DAY,
    }
}

type Asking = HashMap<String, Arc<OnceCell<Option<Arc<Picture>>>>>;

pub struct Artwork {
    http: Http,
    dir: PathBuf,
    asking: Mutex<Asking>,
    /// Until when each picture that failed is left alone.
    failed: Mutex<HashMap<String, Instant>>,
    written: AtomicUsize,
}

impl Artwork {
    pub fn new(http: Http, dir: PathBuf) -> Self {
        Artwork { http, dir, asking: Default::default(), failed: Default::default(), written: AtomicUsize::new(0) }
    }

    async fn get(&self, url: &Url) -> Option<Arc<Picture>> {
        let name = name(url);
        let cell = lock(&self.asking).entry(name.clone()).or_default().clone();
        let picture = cell.get_or_init(|| self.find(url, &name)).await.clone();
        let mut asking = lock(&self.asking);
        if asking.get(&name).is_some_and(|current| Arc::ptr_eq(current, &cell)) {
            asking.remove(&name);
        }
        picture.filter(|picture| !picture.kind.is_empty())
    }

    async fn find(&self, url: &Url, name: &str) -> Option<Arc<Picture>> {
        let path = self.dir.join(name);
        let from = path.clone();
        let kept = tauri::async_runtime::spawn_blocking(move || read(&from)).await.ok().flatten();
        let old = match kept {
            Some((picture, age)) if age < if picture.kind.is_empty() { DAY } else { FRESH } => return Some(Arc::new(picture)),
            Some((picture, _)) => Some(Arc::new(picture)),
            None => None,
        };
        if lock(&self.failed).get(name).is_some_and(|until| Instant::now() < *until) {
            return old;
        }
        let picture = match self.http.picture(url, LARGEST).await {
            Ok(data) => Picture::of(data).unwrap_or_else(Picture::missing),
            Err(IptvError::Http(404 | 410)) => Picture::missing(),
            Err(e) => {
                lock(&self.failed).insert(name.into(), Instant::now() + pause(&e));
                return old;
            }
        };
        let picture = Arc::new(picture);
        self.keep(path, picture.clone()).await;
        Some(picture)
    }

    async fn keep(&self, path: PathBuf, picture: Arc<Picture>) {
        let look = self.written.fetch_add(1, Ordering::Relaxed).is_multiple_of(LOOK);
        let dir = self.dir.clone();
        let work = tauri::async_runtime::spawn_blocking(move || {
            let written = write(&dir, &path, &picture);
            if let Err(e) = written.and_then(|()| if look { trim(&dir, KEPT) } else { Ok(()) }) {
                log::warn!("artwork cache: {e}");
            }
        });
        let _ = work.await;
    }

    /// Whether the picture at `url` can be had again without asking its server.
    fn keeps(&self, url: &Url) -> bool {
        std::fs::metadata(self.dir.join(name(url))).and_then(|about| about.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age < DAY))
    }
}

fn name(url: &Url) -> String {
    Sha256::digest(url.as_str()).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn read(path: &Path) -> Option<(Picture, Duration)> {
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    // Written in the future: the clock was set back since.
    let age = SystemTime::now().duration_since(written).unwrap_or(Duration::MAX);
    Some((Picture::open(std::fs::read(path).ok()?)?, age))
}

fn write(dir: &Path, path: &Path, picture: &Picture) -> Result<(), String> {
    let sealed = picture.sealed()?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    tmp.write_all(&sealed).map_err(|e| e.to_string())?;
    tmp.persist(path).map(|_| ()).map_err(|e| e.to_string())
}

/// Removes the oldest pictures until nine tenths of `most` are left.
fn trim(dir: &Path, most: u64) -> Result<(), String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|file| {
            let file = file.ok()?;
            let about = file.metadata().ok().filter(|about| about.is_file())?;
            Some((about.modified().ok()?, about.len(), file.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    if total <= most {
        return Ok(());
    }
    files.sort();
    for (_, size, path) in files {
        if total <= most / 10 * 9 {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
    Ok(())
}

/// The address in `/<address>`, escaped as a whole.
fn address(path: &str) -> Option<(String, Url)> {
    let text = percent_encoding::percent_decode_str(path.strip_prefix('/')?).decode_utf8().ok()?.into_owned();
    let url = Url::parse(&text).ok().filter(|url| matches!(url.scheme(), "http" | "https"))?;
    Some((text, url))
}

fn answer(status: StatusCode, picture: Option<&Picture>) -> Response<Vec<u8>> {
    let mut response = Response::builder().status(status).header(header::CACHE_CONTROL, "no-store").header("x-content-type-options", "nosniff");
    if let Some(picture) = picture {
        response = response.header(header::CONTENT_TYPE, picture.kind);
    }
    response.body(picture.map(|picture| picture.data.clone()).unwrap_or_default()).expect("static headers")
}

pub fn serve(ctx: UriSchemeContext<'_, Wry>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app: AppHandle = ctx.app_handle().clone();
    let Some((text, url)) = address(request.uri().path()) else { return responder.respond(answer(StatusCode::BAD_REQUEST, None)) };
    tauri::async_runtime::spawn(async move {
        let (asking, asked) = (app.clone(), url.clone());
        let mut work = tauri::async_runtime::spawn(async move { asking.try_state::<Artwork>()?.get(&asked).await });
        match tokio::time::timeout(PATIENCE, &mut work).await {
            Ok(Ok(Some(picture))) => responder.respond(answer(StatusCode::OK, Some(&picture))),
            Ok(_) => responder.respond(answer(StatusCode::NOT_FOUND, None)),
            Err(_) => {
                responder.respond(answer(StatusCode::GATEWAY_TIMEOUT, None));
                // The page showed something else in its place.
                if let Ok(Some(_)) = work.await && app.state::<Artwork>().keeps(&url) {
                    let _ = app.emit("artwork", text);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    #[test]
    fn only_pictures_pass_for_pictures() {
        let kind = |data: &[u8]| Picture::of(data.to_vec()).map(|picture| picture.kind);
        assert_eq!(kind(PNG), Some("image/png"));
        assert_eq!(kind(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
        assert_eq!(kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(kind(b"\0\0\0\x20ftypavif"), Some("image/avif"));
        assert_eq!(kind("\u{feff} <?xml version=\"1.0\"?><svg/>".as_bytes()), Some("image/svg+xml"));
        assert_eq!(kind(b"<!DOCTYPE html><html><svg/>"), None);
        assert_eq!(kind(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(kind(b""), None);
    }

    #[test]
    fn the_address_comes_back_whole_and_only_from_the_web() {
        let url = "http://pic.test/a%20b.png?x=1&y=/2";
        let path = format!("/{}", percent_encoding::utf8_percent_encode(url, percent_encoding::NON_ALPHANUMERIC));
        assert_eq!(address(&path).unwrap().1.as_str(), url);
        assert!(address("/file%3A%2F%2F%2Fetc%2Fpasswd").is_none());
        assert!(address("/").is_none());
    }

    #[test]
    fn the_oldest_pictures_make_room() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..10_u64 {
            let file = std::fs::File::create(dir.path().join(i.to_string())).unwrap();
            file.set_len(100).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 - i)).unwrap();
        }
        trim(dir.path(), 1_000).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 10);
        trim(dir.path(), 500).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["0", "1", "2", "3"]);
    }

    #[tokio::test]
    async fn a_picture_is_downloaded_once_and_a_missing_one_not_asked_again() {
        use wiremock::matchers::path;
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let server = MockServer::start().await;
        let serve = async |at: &str, status: u16, body: &[u8], times: u64| {
            Mock::given(path(at)).respond_with(ResponseTemplate::new(status).set_body_bytes(body)).expect(times).mount(&server).await;
        };
        serve("/logo.png", 200, PNG, 1).await;
        serve("/gone.png", 404, b"", 1).await;
        serve("/page.png", 200, b"<html>Not found</html>", 1).await;
        serve("/down.png", 500, b"", 1).await;
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| Url::parse(&format!("{}/{name}.png", server.uri())).unwrap();
        let first = Artwork::new(Http::new(), dir.path().join("artwork"));
        let (logo, down) = (at("logo"), at("down"));
        let (a, b) = tokio::join!(first.get(&logo), first.get(&logo));
        assert_eq!(a.unwrap().data, PNG);
        assert_eq!(b.unwrap().kind, "image/png");
        for name in ["gone", "page", "down"] {
            assert!(first.get(&at(name)).await.is_none(), "{name}");
        }
        assert!(first.get(&down).await.is_none());
        assert!(first.keeps(&logo) && first.keeps(&at("gone")) && !first.keeps(&down), "written before anyone can ask again");

        let next = Artwork::new(Http::new(), dir.path().join("artwork"));
        assert_eq!(next.get(&logo).await.unwrap().data, PNG);
        assert!(next.get(&at("gone")).await.is_none() && next.get(&at("page")).await.is_none());
        for file in std::fs::read_dir(dir.path().join("artwork")).unwrap() {
            assert!(!std::fs::read(file.unwrap().path()).unwrap().windows(4).any(|part| part == b"\x89PNG"), "kept encrypted");
        }
    }
}
