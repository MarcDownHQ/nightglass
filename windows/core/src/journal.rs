//! The last requests made to providers, for a report a viewer can send when one refuses them: kinds, times and outcomes.
//! Never an address, a name or a title: servers are told apart by a salted digest.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::refusals::refuses;
use crate::xmltv::civil_from_days;

const KEPT: usize = 3_000;
/// What a connection of the player is called. It belongs to a `video`, counted already.
pub(crate) const CONNECTION: &str = "connection";

/// The `player_api.php` actions named in the report. Any other is `other`.
const ACTIONS: [&str; 9] = [
    "get_live_categories", "get_live_streams", "get_vod_categories", "get_vod_streams", "get_vod_info", "get_series_categories", "get_series",
    "get_series_info", "create_link",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Unix milliseconds, when it was asked.
    pub at: i64,
    pub server: String,
    pub what: String,
    /// Asked for by the app rather than by the viewer.
    pub auto: bool,
    pub outcome: String,
    pub ms: u64,
    pub bytes: u64,
    /// Requests and videos open on that server, this one included.
    pub open: usize,
}

#[derive(Default)]
struct Inner {
    salt: String,
    entries: VecDeque<Entry>,
    open: HashMap<String, usize>,
    file: Option<PathBuf>,
    /// Lines in `file`, which is written again once it holds twice what is kept.
    lines: usize,
}

pub struct Journal(Mutex<Inner>);

impl Default for Journal {
    fn default() -> Self {
        Journal(Mutex::new(Inner { salt: Uuid::new_v4().to_string(), ..Default::default() }))
    }
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// What `url` asks for, without anything it names.
pub(crate) fn kind(url: &Url) -> String {
    let field = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    let file = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or_default();
    match (file, field("action")) {
        ("player_api.php" | "portal.php" | "load.php", Some(action)) => {
            if let Some(known) = ACTIONS.iter().find(|a| **a == action) { (*known).into() } else { "other".into() }
        }
        ("player_api.php", None) => "sign-in".into(),
        ("xmltv.php", _) => "guide".into(),
        _ => "file".into(),
    }
}

impl Journal {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Goes on from what `file` kept, and keeps there what follows.
    pub fn keep(&self, file: PathBuf) {
        let mut inner = self.lock();
        if let Ok(read) = std::fs::File::open(&file) {
            let mut lines = std::io::BufReader::new(read).lines().map_while(Result::ok);
            if let Some(salt) = lines.next().filter(|l| Uuid::parse_str(l).is_ok()) {
                inner.salt = salt;
                let mut before: VecDeque<Entry> = lines.filter_map(|l| serde_json::from_str(&l).ok()).collect();
                before.append(&mut inner.entries);
                inner.entries = before;
            }
        }
        inner.file = Some(file);
        inner.trim();
        inner.rewrite();
    }

    fn server(inner: &Inner, url: &Url) -> String {
        let digest = ring::digest::digest(&ring::digest::SHA256, format!("{}{}", inner.salt, url.host_str().unwrap_or_default()).as_bytes());
        digest.as_ref()[..6].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Something opens on the server of `url`: how many are now.
    pub(crate) fn opens(&self, url: &Url) -> usize {
        let mut inner = self.lock();
        let server = Self::server(&inner, url);
        let open = inner.open.entry(server).or_default();
        *open += 1;
        *open
    }

    pub(crate) fn closes(&self, url: &Url) {
        let mut inner = self.lock();
        let server = Self::server(&inner, url);
        if let Some(open) = inner.open.get_mut(&server) {
            *open = open.saturating_sub(1);
        }
    }

    /// Keeps `entry`, about `url`, which has just ended.
    pub(crate) fn note(&self, url: &Url, entry: Entry) {
        let mut inner = self.lock();
        let entry = Entry { at: now_ms() - entry.ms as i64, server: Self::server(&inner, url), ..entry };
        inner.entries.push_back(entry);
        inner.trim();
        if inner.lines >= KEPT * 2 {
            inner.rewrite();
        } else {
            inner.append();
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        self.lock().entries.iter().cloned().collect()
    }

    /// What a viewer can send: a line for each server, then each request.
    pub fn report(&self, about: &str) -> String {
        let entries = self.entries();
        let mut servers: Vec<&str> = Vec::new();
        for e in &entries {
            if !servers.contains(&e.server.as_str()) {
                servers.push(&e.server);
            }
        }
        let mut out = format!("Nightglass connection report\n{about}\nNo address, account or title is included. Times are UTC.\n\n");
        for (i, server) in servers.iter().enumerate() {
            let own: Vec<&Entry> = entries.iter().filter(|e| e.server == *server && e.what != CONNECTION).collect();
            let count = |f: &dyn Fn(&Entry) -> bool| own.iter().filter(|e| f(e)).count();
            let _ = writeln!(
                out,
                "Server {}: {} requests, {} by the app itself, {} refused, {} failed. Longest run of refusals: {}. Most in a second: {}, in a minute: {}, at once: {}. {} KB.",
                i + 1,
                own.len(),
                count(&|e| e.auto),
                count(&refused),
                count(&|e| !refused(e) && (e.outcome == "failed" || e.outcome.parse::<u16>().is_ok())),
                run(&own),
                most_within(&own, 1_000),
                most_within(&own, 60_000),
                own.iter().map(|e| e.open).max().unwrap_or(0),
                own.iter().map(|e| e.bytes).sum::<u64>() / 1024,
            );
        }
        out.push_str("\ntime\tended\tserver\twhat\tasked by\toutcome\tms\tbytes\tat once\n");
        for e in &entries {
            let server = servers.iter().position(|s| *s == e.server).unwrap_or(0) + 1;
            let by = if e.auto { "app" } else { "viewer" };
            let _ = writeln!(out, "{}\t{}\t{server}\t{}\t{by}\t{}\t{}\t{}\t{}", clock(e.at), clock(e.at + e.ms as i64), e.what, e.outcome, e.ms, e.bytes, e.open);
        }
        out
    }
}

impl Inner {
    fn trim(&mut self) {
        let over = self.entries.len().saturating_sub(KEPT);
        self.entries.drain(..over);
    }

    fn append(&mut self) {
        let (Some(file), Some(entry)) = (&self.file, self.entries.back()) else { return };
        let Ok(line) = serde_json::to_string(entry) else { return };
        if std::fs::OpenOptions::new().append(true).open(file).and_then(|mut f| writeln!(f, "{line}")).is_ok() {
            self.lines += 1;
        }
    }

    fn rewrite(&mut self) {
        let Some(file) = &self.file else { return };
        let lines = self.entries.iter().filter_map(|e| serde_json::to_string(e).ok());
        let text = std::iter::once(self.salt.clone()).chain(lines).fold(String::new(), |text, line| text + &line + "\n");
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(file, text).is_ok() {
            self.lines = self.entries.len();
        }
    }
}

fn refused(e: &Entry) -> bool {
    e.outcome == "refused" || e.outcome.parse().is_ok_and(refuses)
}

/// The most refusals each within two seconds of the one before.
fn run(entries: &[&Entry]) -> usize {
    let (mut longest, mut current, mut last) = (0, 0, i64::MIN);
    for e in entries.iter().filter(|e| refused(e)) {
        current = if e.at.saturating_sub(last) <= 2_000 { current + 1 } else { 1 };
        last = e.at;
        longest = longest.max(current);
    }
    longest
}

fn most_within(entries: &[&Entry], ms: i64) -> usize {
    let mut at: Vec<i64> = entries.iter().map(|e| e.at).collect();
    at.sort_unstable();
    let mut first = 0;
    let mut most = 0;
    for (i, t) in at.iter().enumerate() {
        while at[first] <= t - ms {
            first += 1;
        }
        most = most.max(i + 1 - first);
    }
    most
}

fn clock(ms: i64) -> String {
    let secs = ms.div_euclid(1_000);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, ms.rem_euclid(1_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(url: &str) -> Url {
        Url::parse(url).unwrap()
    }

    #[test]
    fn names_requests_without_what_they_hold() {
        for (url, what) in [
            ("http://panel.test/player_api.php?username=me&password=secret", "sign-in"),
            ("http://panel.test/player_api.php?username=me&password=secret&action=get_series_info&series_id=7", "get_series_info"),
            ("http://panel.test/player_api.php?username=me&password=secret&action=me-secret", "other"),
            ("http://panel.test/xmltv.php?username=me&password=secret", "guide"),
            ("http://lists.test/me/secret.m3u", "file"),
        ] {
            assert_eq!(kind(&at(url)), what);
        }
    }

    #[test]
    fn the_report_counts_and_holds_no_address() {
        let journal = Journal::default();
        let (panel, other) = (at("http://panel.test/player_api.php?username=me&password=secret"), at("http://other.test/list.m3u"));
        for outcome in ["403", "404", "refused", "ok", "failed"] {
            let open = journal.opens(&panel);
            journal.note(&panel, Entry { what: kind(&panel), auto: true, outcome: outcome.into(), ms: 5, bytes: 2048, open, ..Default::default() });
            journal.closes(&panel);
        }
        assert_eq!((journal.opens(&panel), journal.opens(&panel), journal.opens(&other)), (1, 2, 1));
        journal.note(&other, Entry { what: kind(&other), outcome: "ok".into(), open: 1, ..Default::default() });
        let report = journal.report("1.0, Linux");
        assert!(report.contains("Server 1: 5 requests, 5 by the app itself, 3 refused, 1 failed. Longest run of refusals: 3."), "{report}");
        assert!(report.contains("Server 2: 1 requests, 0 by the app itself, 0 refused, 0 failed."), "{report}");
        for private in ["panel.test", "other.test", "secret", "username", "list.m3u"] {
            assert!(!report.contains(private), "{private}");
        }
    }

    #[test]
    fn tells_when_and_why_a_video_lost_its_connection() {
        let http = crate::Http::new();
        let film = at("http://panel.test/movie/me/secret/7.mkv");
        http.video_connection(&film, "cut", 60_000, 4096);
        http.video_connection(&film, "458", 20, 0);
        let report = http.journal().report("");
        let entry = &http.journal().entries()[0];
        let line = format!("{}\t{}\t1\tconnection\tviewer\tcut\t60000\t4096", clock(entry.at), clock(entry.at + 60_000));
        assert!(report.contains(&line), "{report}");
        assert!(report.contains("Server 1: 0 requests, 0 by the app itself, 0 refused"), "counted with its video: {report}");
        assert!(!report.contains("secret") && !report.contains("panel.test"), "{report}");
    }

    #[test]
    fn goes_on_after_a_restart_and_stays_small() {
        let file = std::env::temp_dir().join(format!("nightglass-journal-{}.log", Uuid::new_v4()));
        let panel = at("http://panel.test/");
        let first = Journal::default();
        first.keep(file.clone());
        let entry = |outcome: &str| Entry { what: "file".into(), outcome: outcome.into(), ..Default::default() };
        first.note(&panel, entry("403"));
        let next = Journal::default();
        next.keep(file.clone());
        assert_eq!(next.entries(), first.entries());
        for _ in 0..KEPT * 2 + 5 {
            next.note(&panel, entry("ok"));
        }
        assert_eq!(next.entries().len(), KEPT);
        assert_eq!(next.entries()[0].server, first.entries()[0].server, "the same server keeps its name");
        assert!(std::fs::read_to_string(&file).unwrap().lines().count() <= KEPT * 2 + 1);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn counts_what_falls_within_a_moment() {
        let entry = |at| Entry { at, server: "s".into(), what: "file".into(), auto: true, outcome: "403".into(), ms: 0, bytes: 0, open: 1 };
        let entries: Vec<Entry> = [0, 500, 999, 1_000, 5_000].map(entry).into();
        let entries: Vec<&Entry> = entries.iter().collect();
        assert_eq!((most_within(&entries, 1_000), most_within(&entries, 60_000), run(&entries)), (3, 5, 4));
        assert_eq!(clock(1_798_761_600_042), "2027-01-01 00:00:00.042");
    }
}
