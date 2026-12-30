use std::io::ErrorKind;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nightglass_core::{Channel, Config, Http, Playback, Provider, RelayServer, Retirement, Sharing, Source, lock, poolable};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::{Registry, access, merge_headers};

type Result<T> = std::result::Result<T, &'static str>;

const HELPER: &str = "bubo-nightglass";
const LIST_LIMIT: u64 = 64 * 1024;
/// The television among the views `Http` knows.
pub const VIEW: &str = "cast";
const START: Duration = Duration::from_secs(15);

#[derive(Deserialize, Serialize)]
pub struct Tv {
    id: String,
    name: String,
}

fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn spawn(path: &Path, args: &[&str]) -> Result<Child> {
    Command::new(path)
        .args(args)
        .kill_on_drop(true)
        .stdin(if args[0] == "cast" { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| if e.kind() == ErrorKind::NotFound { "missing" } else { "helper" })
}

fn helper(args: &[&str]) -> Result<Child> {
    match spawn(Path::new(HELPER), args) {
        Err("missing") => spawn(&std::env::home_dir().ok_or("missing")?.join(".local/bin").join(HELPER), args),
        other => other,
    }
}

async fn list(mut child: Child) -> Result<Vec<Tv>> {
    let mut json = Vec::new();
    child.stdout.take().ok_or("helper")?.take(LIST_LIMIT + 1).read_to_end(&mut json).await.map_err(|_| "helper")?;
    if json.len() as u64 > LIST_LIMIT || !child.wait().await.is_ok_and(|s| s.success()) {
        return Err("helper");
    }
    let tvs: Vec<Tv> = serde_json::from_slice(&json).map_err(|_| "helper")?;
    let mut seen = std::collections::HashSet::new();
    for tv in &tvs {
        if !valid_id(&tv.id) || !seen.insert(&tv.id) || tv.name.trim().is_empty() || tv.name.len() > 256 || tv.name.chars().any(char::is_control) {
            return Err("helper");
        }
    }
    Ok(tvs)
}

#[tauri::command]
pub async fn cast_list(cast: State<'_, Cast>, id: String) -> Result<Vec<Tv>> {
    cast.list(id, || helper(&["list"])).await
}

struct Input {
    provider: Arc<dyn Provider>,
    config: Config,
    playback: Playback,
}

async fn resolve(provider: Arc<dyn Provider>, config: Config, channel: Channel) -> Result<Input> {
    if channel.protected || !provider.shareable(&config, &channel).await {
        return Err("blocked");
    }
    let mut playback = provider.stream_url(&config, &channel).await.map_err(|_| "resolve")?;
    if !poolable(&playback) {
        return Err("blocked");
    }
    merge_headers(&mut playback, &channel.headers);
    Ok(Input { provider, config, playback })
}

struct Session {
    id: String,
    paired: Vec<String>,
    input: Option<Input>,
    stop: watch::Sender<()>,
}

#[derive(Default)]
pub struct Cast {
    session: Mutex<Option<Session>>,
    running: tokio::sync::Mutex<Retirement>,
}

impl Cast {
    /// False when there was nothing to stop.
    pub fn stop(&self, id: Option<&str>) -> bool {
        let mut slot = lock(&self.session);
        let stops = slot.as_ref().is_some_and(|s| id.is_none_or(|id| id == s.id));
        if stops {
            *slot = None;
        }
        stops
    }

    pub async fn shutdown(&self) -> bool {
        self.stop(None);
        self.running.lock().await.drained()
    }

    fn with<T>(&self, id: &str, action: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
        let mut slot = lock(&self.session);
        action(slot.as_mut().filter(|s| s.id == id).ok_or("stopped")?)
    }

    async fn list(&self, id: String, start: impl FnOnce() -> Result<Child>) -> Result<Vec<Tv>> {
        let (stop, mut cancelled) = watch::channel(());
        {
            let mut slot = lock(&self.session);
            *slot = Some(Session { id: id.clone(), paired: Vec::new(), input: None, stop });
        }
        let tvs = tokio::select! {
            _ = cancelled.changed() => return Err("stopped"),
            result = timeout(Duration::from_secs(5), list(start()?)) => result.map_err(|_| "timeout")??,
        };
        self.with(&id, |s| {
            s.paired = tvs.iter().map(|t| t.id.clone()).collect();
            Ok(tvs)
        })
    }

    async fn prepare(&self, id: &str, resolve: impl Future<Output = Result<Input>>) -> Result<()> {
        let mut cancelled = self.with(id, |s| {
            if s.paired.is_empty() {
                return Err("stopped");
            }
            s.input = None;
            Ok(s.stop.subscribe())
        })?;
        let input = tokio::select! {
            _ = cancelled.changed() => return Err("stopped"),
            answer = timeout(START, resolve) => answer.map_err(|_| "timeout")??,
        };
        self.with(id, |s| {
            s.input = Some(input);
            Ok(())
        })
    }

    async fn run(&self, id: &str, tv: &str, relay: &RelayServer, start: impl FnOnce() -> Result<Child>, ready: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut previous = self.running.lock().await;
        if !previous.drained() {
            return Err("draining");
        }
        let (input, cancelled) = self.with(id, |s| {
            if !s.paired.iter().any(|paired| paired == tv) {
                return Err("helper");
            }
            let input = s.input.take().ok_or("stopped")?;
            s.paired.clear();
            Ok((input, s.stop.subscribe()))
        })?;
        let result = relay_to_tv(input, relay, &mut previous, start, ready, cancelled).await;
        self.stop(Some(id));
        result
    }
}

#[tauri::command]
pub async fn cast_prepare(cast: State<'_, Cast>, registry: State<'_, Registry>, id: String, source: Source, channel: Channel) -> Result<()> {
    access::require_playback().map_err(|_| "blocked")?;
    cast.prepare(&id, async {
        let provider = registry.get(&source.provider).await.map_err(|_| "resolve")?;
        resolve(provider, source.config, channel).await
    }).await
}

#[tauri::command]
pub fn cast_stop(cast: State<'_, Cast>, id: String) {
    cast.stop(Some(&id));
}

#[tauri::command]
pub async fn cast_run(cast: State<'_, Cast>, relay: State<'_, RelayServer>, http: State<'_, Http>, id: String, tv: String, ready: ipc::Channel<()>) -> Result<()> {
    let upstream = cast.with(&id, |s| Ok(s.input.as_ref().map(|input| input.playback.url.clone())))?;
    if http.plays_in(VIEW, upstream, async {}).await.is_none() {
        return Err("stopped");
    }
    let result = cast.run(&id, &tv, &relay, || helper(&["cast", &tv]), || ready.send(()).map_err(|_| "stopped")).await;
    http.stopped(VIEW);
    result
}

async fn relay_to_tv(input: Input, relay: &RelayServer, retirement: &mut Retirement, start: impl FnOnce() -> Result<Child>, ready: impl FnOnce() -> Result<()>, mut cancelled: watch::Receiver<()>) -> Result<()> {
    access::require_playback().map_err(|_| "blocked")?;
    let local = relay.relay(input.provider, input.config, input.playback, Sharing::Off).await.map_err(|_| "resolve")?;
    let result = async {
        if cancelled.has_changed().is_err() {
            return Ok(());
        }
        let mut child = start()?;
        let result = tokio::select! {
            biased;
            _ = cancelled.changed() => Ok(()),
            result = send(&mut child, local.url.as_str(), ready) => result,
        };
        drop(child.stdin.take());
        if timeout(Duration::from_secs(1), child.wait()).await.is_err() {
            let _ = child.kill().await;
        }
        result
    }.await;
    *retirement = relay.revoke(local.url.as_str());
    retirement.wait().await;
    result
}

async fn send(child: &mut Child, local: &str, ready: impl FnOnce() -> Result<()>) -> Result<()> {
    timeout(START, async {
        child.stdin.as_mut().ok_or("helper")?.write_all(format!("{local}\n").as_bytes()).await.map_err(|_| "connect")?;
        let mut response = [0; 6];
        child.stdout.as_mut().ok_or("helper")?.read_exact(&mut response).await.map_err(|_| "connect")?;
        if &response != b"ready\n" {
            return Err("connect");
        }
        ready()
    }).await.map_err(|_| "timeout")??;
    // Child::wait closes attached stdin, which is Bubo’s stop signal.
    let _keep_alive = child.stdin.take();
    let _ = child.wait().await;
    Err("disconnected")
}

#[cfg(test)]
mod tests;
