//! Import a provider from a document, a direct link or a one-use LAN transfer.
use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, Request, Response, StatusCode, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use nightglass_core::lock;
use tauri::State;
use tokio::{net::TcpListener, sync::oneshot, task::JoinSet, time::timeout};
use url::Url;
use uuid::Uuid;

use crate::{Plugins, Registry};

pub(super) const LIMIT: usize = 16 << 20;
const LIFETIME: Duration = Duration::from_secs(300);
const EXPIRED: &str = "Transfer expired. Scan a new code.";
const INVALID: &str = "Choose a .wasm plugin up to 16 MB.";

struct File {
    name: String,
    bytes: Bytes,
}

fn filename(name: &str) -> Result<String, String> {
    let name = percent_encoding::percent_decode_str(name).decode_utf8().map_err(|_| INVALID)?;
    if name.len() > 200 || name.starts_with('.') || name.contains(['/', '\\', ':']) || name.chars().any(char::is_control) || !name.ends_with(".wasm") {
        return Err(INVALID.into());
    }
    Ok(name.into_owned())
}

impl File {
    fn new(name: String, bytes: Bytes) -> Result<Self, String> {
        if bytes.len() > LIMIT || !bytes.starts_with(b"\0asm") {
            return Err(INVALID.into());
        }
        Ok(Self { name, bytes })
    }

    async fn install(self, registry: &Registry) -> Result<Plugins, String> {
        let dir = tempfile::tempdir_in(registry.dir.parent().ok_or("Missing app folder")?).map_err(|e| e.to_string())?;
        let path = dir.path().join(self.name);
        std::fs::write(&path, self.bytes).map_err(|e| e.to_string())?;
        registry.install(&path, None).await
    }
}

#[cfg(target_os = "android")]
pub(super) async fn document(app: &tauri::AppHandle, registry: &Registry, path: &str) -> Result<Plugins, String> {
    use std::io::Read;
    use tauri::Manager;
    use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
    let (name, input) = if let Ok(uri) = Url::parse(path)
        && uri.scheme() == "content"
    {
        let display = app.state::<crate::android::Player>().document_name(&uri)?;
        let name = filename(&display)?;
        let input = app.fs().open(FilePath::Url(uri), OpenOptions::new()).map_err(|e| e.to_string())?;
        (name, input)
    } else {
        let inbox = app.state::<crate::android::Player>().plugin_inbox()?;
        let root = std::path::Path::new(inbox["dir"].as_str().ok_or(INVALID)?);
        let file = std::path::Path::new(path);
        if file.parent() != Some(root) || file.is_symlink() || !file.is_file() {
            return Err(INVALID.into());
        }
        let name = filename(file.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?)?;
        (name, std::fs::File::open(file).map_err(|e| e.to_string())?)
    };
    let mut bytes = vec![];
    input.take(LIMIT as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    File::new(name, bytes.into())?.install(registry).await
}

fn allowed(url: &Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && (url.scheme() == "https" || (url.scheme() == "http" && matches!(url.host(), Some(url::Host::Ipv4(ip)) if ip.is_private() || ip.is_loopback())))
}

async fn download(http: &nightglass_core::Http, address: &str) -> Result<File, String> {
    let url = Url::parse(address.trim()).ok().filter(allowed).ok_or("Use HTTPS or a local network address.")?;
    let name = url.path().rsplit('/').next().unwrap_or_default().to_owned();
    let mut response = http
        .open(nightglass_core::Request::get(url))
        .await
        .map_err(|_| "Could not download the plugin.")?;
    if !allowed(&response.url) {
        return Err("Use HTTPS or a local network address.".into());
    }
    if !(200..300).contains(&response.status) {
        return Err(format!("HTTP {}", response.status));
    }
    let final_name = response.url.path().rsplit('/').next().unwrap_or_default();
    let name = filename(&name).or_else(|_| filename(final_name))?;
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(|_| "Could not download the plugin.")? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err(INVALID.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    File::new(name, bytes.into())
}

#[tauri::command]
pub async fn plugin_url(registry: State<'_, Registry>, url: String) -> Result<Plugins, String> {
    timeout(Duration::from_secs(60), download(&registry.http, &url))
        .await
        .map_err(|_| "Download timed out.")??
        .install(&registry)
        .await
}

#[derive(Default)]
pub struct Transfers(Mutex<Option<Session>>);

struct Session {
    id: String,
    cancel: oneshot::Sender<()>,
    incoming: Option<oneshot::Receiver<File>>,
    pending: Option<File>,
}

#[derive(serde::Serialize)]
pub struct Code {
    id: String,
    svg: String,
}

#[derive(serde::Serialize)]
pub struct Upload {
    name: String,
    size: usize,
}

// UDP connect selects the outgoing interface without sending a packet.
fn local_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 80)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(addr) if addr.ip().is_private() => Some(*addr.ip()),
        _ => None,
    }
}

#[tauri::command]
pub async fn plugin_pair(transfers: State<'_, Transfers>) -> Result<Code, String> {
    let ip = local_ip().ok_or("Connect to a local network to receive a plugin.")?;
    let listener = TcpListener::bind((ip, 0)).await.map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().simple().to_string();
    let address = format!("http://{}/{id}", listener.local_addr().map_err(|e| e.to_string())?);
    let svg = crate::link_qr(&address).ok_or("Could not encode the transfer address.")?;
    let (send, incoming) = oneshot::channel();
    let (cancel, stopped) = oneshot::channel();
    let path = format!("/{id}");
    *lock(&transfers.0) = Some(Session {
        id: id.clone(),
        incoming: Some(incoming),
        pending: None,
        cancel,
    });
    tokio::spawn(async move {
        tokio::select! {
            _ = stopped => {},
            _ = timeout(LIFETIME, serve(listener, path, send)) => {},
        }
    });
    Ok(Code { id, svg })
}

#[tauri::command]
pub async fn plugin_receive(transfers: State<'_, Transfers>, id: String) -> Result<Upload, String> {
    let incoming = lock(&transfers.0)
        .as_mut()
        .filter(|s| s.id == id)
        .and_then(|s| s.incoming.take())
        .ok_or(EXPIRED)?;
    let file = incoming.await.map_err(|_| EXPIRED)?;
    let result = Upload {
        name: file.name.clone(),
        size: file.bytes.len(),
    };
    lock(&transfers.0).as_mut().filter(|s| s.id == id).ok_or(EXPIRED)?.pending = Some(file);
    Ok(result)
}

// Only the receiving device can commit a transfer. Closing the dialog drops the bytes and listener.
#[tauri::command]
pub async fn plugin_finish(transfers: State<'_, Transfers>, registry: State<'_, Registry>, id: String, install: bool) -> Result<Option<Plugins>, String> {
    let session = lock(&transfers.0).take_if(|s| s.id == id).ok_or(EXPIRED)?;
    let _ = session.cancel.send(());
    if !install {
        return Ok(None);
    }
    session.pending.ok_or(EXPIRED)?.install(&registry).await.map(Some)
}

async fn serve(listener: TcpListener, path: String, send: oneshot::Sender<File>) {
    let mut jobs = JoinSet::new();
    loop {
        tokio::select! {
            done = jobs.join_next(), if !jobs.is_empty() => {
                if let Some(Ok(Some(upload))) = done {
                    let _ = send.send(upload);
                    break;
                }
            }
            next = listener.accept(), if jobs.len() < 4 => {
                let Ok((socket, _)) = next else {break};
                let path = path.clone();
                jobs.spawn(async move {
                    let file = Mutex::new(None);
                    let handler = service_fn(|request| async {
                        let (reply, upload) = handle(request, &path).await;
                        *lock(&file) = upload;
                        Ok::<_, Infallible>(reply)
                    });
                    let conn = http1::Builder::new().keep_alive(false).serve_connection(TokioIo::new(socket), handler);
                    let _ = timeout(Duration::from_secs(40),conn).await;
                    lock(&file).take()
                });
            }
        }
    }
}

type Reply = (Response<Full<Bytes>>, Option<File>);

fn reply(status: StatusCode, text: &'static str) -> Reply {
    let response = Response::builder()
        .status(status)
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Cache-Control", "no-store")
        .header("Referrer-Policy", "no-referrer")
        .header(
            "Content-Security-Policy",
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'",
        )
        .body(Full::new(Bytes::from_static(text.as_bytes())))
        .unwrap();
    (response, None)
}

async fn handle(request: Request<Incoming>, path: &str) -> Reply {
    if request.uri().path() != path {
        return reply(StatusCode::NOT_FOUND, "Not found");
    }
    if request.method() == Method::GET {
        return reply(StatusCode::OK, include_str!("send-plugin.html"));
    }
    if request.method() != Method::POST {
        return reply(StatusCode::METHOD_NOT_ALLOWED, "POST required");
    }
    let Some(name) = request
        .headers()
        .get("X-Plugin-Name")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| filename(s).ok())
    else {
        return reply(StatusCode::BAD_REQUEST, INVALID);
    };
    let Ok(data) = Limited::new(request.into_body(), LIMIT).collect().await else {
        return reply(StatusCode::PAYLOAD_TOO_LARGE, INVALID);
    };
    match File::new(name, data.to_bytes()) {
        Err(_) => reply(StatusCode::BAD_REQUEST, INVALID),
        Ok(file) => (reply(StatusCode::OK, "Confirm installation on the receiving device.").0, Some(file)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nightglass_core::{Http, Request as Download};

    #[test]
    fn only_a_single_wasm_filename_can_be_written() {
        assert_eq!(filename("my%20plugin.wasm").unwrap(), "my plugin.wasm");
        for name in [
            "..%2fother.wasm",
            "%2Fetc%2Fx.wasm",
            "C:%5Cfile.wasm",
            "x%00.wasm",
            ".wasm",
            "x.wasm.part",
            "run.exe",
        ] {
            assert!(filename(name).is_err(), "{name}");
        }
        assert!(File::new("x.wasm".into(), Bytes::from_static(b"<html>not a plugin")).is_err());
    }

    #[test]
    fn require_https_outside_the_local_network() {
        for u in [
            "http://localhost.example/foo.wasm",
            "http://example.org/a.wasm",
            "file:///tmp/x.wasm",
            "https://user:pass@example.org/x.wasm",
        ] {
            assert!(!allowed(&Url::parse(u).unwrap()));
        }
        for u in ["https://example.org/a.wasm", "http://192.168.10.2:4000/a.wasm"] {
            assert!(allowed(&Url::parse(u).unwrap()));
        }
    }

    #[tokio::test]
    async fn transfer_accepts_one_file_on_the_random_path_and_only_stages_it() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (send, incoming) = oneshot::channel();
        let server = tokio::spawn(serve(listener, "/random".to_string(), send));
        let http = Http::new();
        let get = |path: &str| Download::get(Url::parse(&format!("{base}/{path}")).unwrap());
        assert_eq!(http.send(get("wrong")).await.unwrap().status, 404);
        assert_eq!(http.send(get("random")).await.unwrap().status, 200);
        let mut req = get("random");
        req.method = "POST".into();
        req.body = Some(b"\0asmexample".to_vec());
        req.headers = vec![("X-Plugin-Name".into(), "..%2Fx.wasm".into())];
        assert_eq!(http.send(req.clone()).await.unwrap().status, 400);
        req.headers[0].1 = "x.wasm".into();
        assert_eq!(http.send(req).await.unwrap().status, 200);
        let staged = incoming.await.unwrap();
        assert_eq!(staged.name, "x.wasm");
        assert_eq!(staged.bytes.as_ref(), b"\0asmexample");
        server.await.unwrap();
        assert!(http.send(get("random")).await.is_err());
    }

    #[tokio::test]
    async fn direct_link_with_query_and_invalid_content() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for body in [b"\0asmexample".as_slice(), b"<html>"] {
                let (stream, _) = listener.accept().await.unwrap();
                let service = service_fn(move |_| async move { Ok::<_, Infallible>(Response::new(Full::new(Bytes::from_static(body)))) });
                http1::Builder::new()
                    .keep_alive(false)
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                    .unwrap();
            }
        });
        let http = Http::new();
        let file = download(&http, &format!("{base}/example.wasm?token=123")).await.unwrap();
        assert_eq!(file.name, "example.wasm");
        assert!(download(&http, &format!("{base}/error.wasm")).await.is_err());
        server.await.unwrap();
    }
}
