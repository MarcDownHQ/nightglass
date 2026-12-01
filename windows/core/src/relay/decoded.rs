//! Video that Widevine only releases through its own decoder, as Google's desktop CDM does for video keys. The relay
//! pulls the DASH or HLS stream itself: each video sample goes through the CDM's decoder, each sound sample through its
//! decryption, and mpv gets a Matroska stream of the pictures and the sound with their timestamps, in memory, from
//! a `nightglass-cdm://` address it reads through its stream callbacks.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::{Buf, Bytes};
use nightglass_drm::DrmError;
use nightglass_drm::decode::{AnnexB, Frame, PixelFormat, VideoConfig, VideoDecoder};
use nightglass_drm::mp4::{Colour, Init, Segment};
use nightglass_drm::protocol::{Codec, Sample, Scheme};
use tokio::sync::{Notify, Semaphore, mpsc, watch};
use tokio::task::JoinSet;
use url::Url;
use uuid::Uuid;

use super::dash::{ByteRange, Source};
use super::matroska::{self, Index, Track};
use super::protected::{Protection, track_key};
use super::pull::{Kind, Mpd, Rep, Seg};
use super::pull_hls::{self, Eras, Followed};
use super::{Session, lock};
use crate::{Http, IptvError, Result};

pub const SCHEME: &str = "nightglass-cdm";

/// How far behind the newest segment a live stream starts, in segments.
const LIVE_DELAY: usize = 3;
/// Blocks between the muxer and mpv.
const ROOM: usize = 24;
/// Pictures decoded ahead of the muxer.
const PICTURES_AHEAD: usize = 4;
/// A stream mpv has not opened by then is dropped.
const UNCLAIMED: Duration = Duration::from_secs(60);
/// Pictures in a row the decoder may refuse before the stream fails.
const REFUSED_IN_A_ROW: u32 = 250;

/// The height a picture shown `shown` pixels high is decoded at, at most: a multi-view tile gets 540p or 720p, the
/// full player 1080p.
pub fn height_cap(shown: Option<u32>) -> u32 {
    match shown {
        None => 1080,
        Some(h) if h <= 540 => 540,
        Some(_) => 720,
    }
}

static STREAMS: LazyLock<Mutex<HashMap<String, Arc<Pipe>>>> = LazyLock::new(Mutex::default);

/// The stream at `address` (`nightglass-cdm://…`), for its one reader.
pub fn open_stream(address: &str) -> Option<Stream> {
    let token = address.strip_prefix(SCHEME)?.strip_prefix("://")?.trim_end_matches('/');
    let pipe = lock(&STREAMS).remove(token)?;
    lock(&pipe.state).opened = true;
    Some(Stream(pipe))
}

/// Whether the stream at `address` was opened and has a continuation waiting: its pictures changed size, and mpv
/// opens it again to take the new size.
pub fn continues(address: &str) -> bool {
    address.strip_prefix(SCHEME).and_then(|a| a.strip_prefix("://")).is_some_and(|token| lock(&STREAMS).contains_key(token.trim_end_matches('/')))
}

/// `pipe` for mpv to open at `token`'s address, dropped when it isn't within `UNCLAIMED`.
fn register(token: &str, pipe: Arc<Pipe>) {
    lock(&STREAMS).insert(token.to_string(), pipe.clone());
    let token = token.to_string();
    tokio::spawn(async move {
        tokio::time::sleep(UNCLAIMED).await;
        if !lock(&pipe.state).opened {
            let mut streams = lock(&STREAMS);
            if streams.get(&token).is_some_and(|p| Arc::ptr_eq(p, &pipe)) {
                streams.remove(&token);
            }
            drop(streams);
            pipe.close();
        }
    });
}

/// A decoded stream being read. Dropping it stops the pulling and the decoding.
pub struct Stream(Arc<Pipe>);

impl Stream {
    /// Blocks until bytes come; 0 once the stream has ended.
    pub fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }

    /// The read under way, and any after it, give up.
    pub fn cancel(&self) {
        let mut state = lock(&self.0.state);
        state.cancelled = true;
        self.0.changed.notify_all();
    }

    /// Whether `seek` can move it: a stream with an end, not a live one.
    pub fn seekable(&self) -> bool {
        lock(&self.0.state).restart.is_some()
    }

    /// The bytes from `offset` on come next: anywhere in the header, or where a cue points. The pictures and the
    /// sound start again from that cue's segment.
    pub fn seek(&self, offset: u64) -> std::io::Result<()> {
        self.0.seek(offset)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Blocks from the muxer to mpv's reading thread.
struct Pipe {
    state: Mutex<PipeState>,
    changed: Condvar,
    room: Semaphore,
    gone: Notify,
}

#[derive(Default)]
struct PipeState {
    /// Each with whether it holds a place in `room`.
    chunks: VecDeque<(Bytes, bool)>,
    finished: Option<Option<String>>,
    cancelled: bool,
    closed: bool,
    opened: bool,
    /// What the muxer pushes for: anything for an earlier one is dropped.
    generation: u64,
    /// The offset of the next byte read.
    position: u64,
    header: Option<Bytes>,
    cues: usize,
    /// Where seeks go, the new generation and the cue to start from; none for a live stream.
    restart: Option<mpsc::UnboundedSender<(u64, usize)>>,
}

impl Pipe {
    fn new(restart: Option<mpsc::UnboundedSender<(u64, usize)>>) -> Self {
        Pipe { state: Mutex::new(PipeState { restart, ..PipeState::default() }), changed: Condvar::new(), room: Semaphore::new(ROOM), gone: Notify::new() }
    }

    /// False once the reader has gone or a seek made `generation` stale.
    async fn push(&self, generation: u64, chunk: Vec<u8>) -> bool {
        self.push_kept(generation, chunk.into(), None).await
    }

    /// The stream's header, kept for seeks into it, with as many cues as it has.
    async fn push_header(&self, generation: u64, header: Vec<u8>, cues: usize) -> bool {
        self.push_kept(generation, header.into(), Some(cues)).await
    }

    async fn push_kept(&self, generation: u64, chunk: Bytes, header: Option<usize>) -> bool {
        let Ok(permit) = self.room.acquire().await else { return false };
        permit.forget();
        let mut state = lock(&self.state);
        if state.closed || state.generation != generation {
            self.room.add_permits(1);
            return false;
        }
        if let Some(cues) = header {
            (state.header, state.cues) = (Some(chunk.clone()), cues);
        }
        state.chunks.push_back((chunk, true));
        self.changed.notify_all();
        true
    }

    fn has_header(&self) -> bool {
        lock(&self.state).header.is_some()
    }

    fn finish(&self, generation: u64, error: Option<String>) {
        let mut state = lock(&self.state);
        if state.generation == generation {
            state.finished.get_or_insert(error);
            self.changed.notify_all();
        }
    }

    fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut state = lock(&self.state);
        loop {
            if state.cancelled {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            if let Some((front, held)) = state.chunks.front_mut() {
                let n = front.len().min(buf.len());
                buf[..n].copy_from_slice(&front[..n]);
                front.advance(n);
                if front.is_empty() {
                    if *held {
                        self.room.add_permits(1);
                    }
                    state.chunks.pop_front();
                }
                state.position += n as u64;
                return Ok(n);
            }
            if let Some(finished) = &state.finished {
                return match finished {
                    None => Ok(0),
                    Some(e) => Err(std::io::Error::other(e.clone())),
                };
            }
            state = self.changed.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn seek(&self, offset: u64) -> std::io::Result<()> {
        let unsupported = || std::io::Error::new(std::io::ErrorKind::Unsupported, format!("no cue at byte {offset}"));
        let mut state = lock(&self.state);
        if offset == state.position {
            return Ok(());
        }
        let (Some(header), Some(restart)) = (state.header.clone(), state.restart.clone()) else { return Err(unsupported()) };
        let length = header.len() as u64;
        let (cue, lead) = match offset.checked_sub(length) {
            None => (0, Some(header.slice(offset as usize..))),
            Some(after) if after % matroska::STRIDE == 0 && ((after / matroska::STRIDE) as usize) < state.cues => ((after / matroska::STRIDE) as usize, None),
            Some(_) => return Err(unsupported()),
        };
        state.generation += 1;
        let held = state.chunks.iter().filter(|(_, held)| *held).count();
        self.room.add_permits(held);
        state.chunks.clear();
        state.chunks.extend(lead.map(|l| (l, false)));
        state.finished = None;
        state.position = offset;
        restart.send((state.generation, cue)).map_err(|_| std::io::Error::other("the stream has stopped"))?;
        self.changed.notify_all();
        Ok(())
    }

    fn close(&self) {
        let mut state = lock(&self.state);
        state.closed = true;
        state.chunks.clear();
        state.restart = None;
        self.room.close();
        self.changed.notify_all();
        self.gone.notify_one();
    }
}

/// Where a stream's blocks go: the pipe mpv reads, replaced by another at the same address when the pictures change
/// size.
struct Out {
    token: String,
    pipe: Mutex<Arc<Pipe>>,
}

impl Out {
    fn pipe(&self) -> Arc<Pipe> {
        lock(&self.pipe).clone()
    }

    /// A new pipe for `generation`, waiting for mpv to open the address again; the one it reads ends once read.
    fn reopen(&self, generation: u64) -> Arc<Pipe> {
        let old = self.pipe();
        let restart = lock(&old.state).restart.clone();
        let fresh = Arc::new(Pipe::new(restart));
        lock(&fresh.state).generation = generation;
        *lock(&self.pipe) = fresh.clone();
        register(&self.token, fresh.clone());
        old.finish(generation, None);
        old.gone.notify_one();
        fresh
    }

    /// Once mpv has closed the pipe it reads.
    async fn gone(&self) {
        loop {
            let pipe = self.pipe();
            pipe.gone.notified().await;
            if Arc::ptr_eq(&pipe, &self.pipe()) && lock(&pipe.state).closed {
                return;
            }
        }
    }
}

fn now_micros() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as i64)
}

fn drm_error(e: DrmError) -> IptvError {
    IptvError::Drm(e.to_string())
}

/// A stream whose video the CDM only releases decoded.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Address {
    Dash(Url),
    /// A master or media playlist of fMP4 segments.
    Hls(Url),
}

/// Where the segments are listed.
enum Listing {
    Dash(Url),
    /// The playlist opened and where it was, the media playlists followed, and what they said last of each segment,
    /// by media sequence number.
    Hls { master: (String, Url), followed: Mutex<Vec<Followed>>, known: Mutex<HashMap<Url, pull_hls::Known>> },
}

/// What every task of one stream shares.
struct Shared {
    session: Arc<Session>,
    http: Http,
    protection: Arc<Protection>,
    listing: Listing,
    /// Where timestamp 0 lies, in the microseconds samples are timed in.
    origin: i64,
    /// The shift the first track to reach each HLS discontinuity sequence chose.
    eras: Mutex<HashMap<u64, i64>>,
    /// Why the stream stopped, when a task failed.
    failure: Mutex<Option<String>>,
    /// The manifest as last fetched, for the walkers.
    latest: watch::Sender<Arc<Mpd>>,
}

impl Shared {
    async fn fetch(&self, url: &Url, range: Option<ByteRange>) -> Result<Vec<u8>> {
        Ok(self.session.fetch(&self.http, url, range).await?.body)
    }

    async fn mpd(&self) -> Result<Mpd> {
        match &self.listing {
            Listing::Dash(manifest) => {
                let body = self.fetch(manifest, None).await?;
                Mpd::parse(&String::from_utf8_lossy(&body), manifest, now_micros()).ok_or_else(|| IptvError::BadResponse(format!("{manifest}: not a DASH manifest")))
            }
            Listing::Hls { followed, known, .. } => {
                let followed = lock(followed).clone();
                let mut lists: Vec<(Followed, pull_hls::Playlist)> = Vec::new();
                for track in &followed {
                    if let Some((_, list)) = lists.iter().find(|(f, _)| f.url == track.url) {
                        let list = list.clone();
                        lists.push((track.clone(), list));
                        continue;
                    }
                    let body = self.fetch(&track.url, None).await?;
                    let previous = lock(known).get(&track.url).cloned().unwrap_or_default();
                    let list = pull_hls::playlist(&String::from_utf8_lossy(&body), &track.url, now_micros(), &previous).map_err(drm_error)?;
                    lock(known).insert(track.url.clone(), list.segments.iter().map(|(n, seg, _)| (*n, (seg.start, seg.discontinuity.unwrap_or(0)))).collect());
                    lists.push((track.clone(), list));
                }
                Ok(pull_hls::manifest(&lists))
            }
        }
    }

    /// Whether the licence gave the key of `rep`, when it is known.
    fn fits(&self, rep: &Rep) -> bool {
        let kid = rep.kid.or_else(|| rep.init.as_ref().and_then(|init| self.protection.known(&track_key(init))));
        kid.is_none_or(|k| self.protection.licensed(&k))
    }

    fn fail(&self, why: String) {
        log::warn!("relay: decoded stream: {why}");
        lock(&self.failure).get_or_insert(why);
    }
}

/// How a track finds its representation again in each refresh of the manifest.
#[derive(Clone, Debug)]
struct Choice {
    kind: Kind,
    id: String,
    lang: Option<String>,
    cap: u32,
}

impl Choice {
    /// Its segments in every period, each with its init segment, in order: in a period without its representation,
    /// those of the one it would choose among those whose key the licence gave.
    fn segments(&self, mpd: &Mpd, shared: &Shared) -> Vec<(Seg, Option<Source>)> {
        let mut found = Vec::new();
        for period in &mpd.periods {
            let sets = period.sets.iter().filter(|s| s.kind == self.kind && (self.kind != Kind::Audio || s.lang == self.lang));
            let reps: Vec<_> = sets.flat_map(|s| &s.reps).filter(|r| !r.segments.is_empty() && (r.id == self.id || shared.fits(r))).collect();
            let rep = reps.iter().find(|r| r.id == self.id).copied().or_else(|| match self.kind {
                Kind::Video => pick_video(reps.iter().copied(), self.cap),
                _ => reps.iter().max_by_key(|r| r.bandwidth).copied(),
            });
            if let Some(rep) = rep {
                found.extend(rep.segments.iter().map(|s| (s.clone(), rep.init.clone())));
            }
        }
        found
    }

    /// The segment after the one that started at `last`.
    fn next(&self, mpd: &Mpd, shared: &Shared, last: i64) -> Option<(Seg, Option<Source>)> {
        self.segments(mpd, shared).into_iter().find(|(s, _)| s.start > last + 1000)
    }
}

/// The tallest representation no taller than `cap`, the richest among those; the smallest when all are taller.
fn pick_video<'a>(reps: impl Iterator<Item = &'a Rep> + Clone, cap: u32) -> Option<&'a Rep> {
    reps.clone().filter(|r| r.height <= cap).max_by_key(|r| (r.height, r.bandwidth)).or_else(|| reps.min_by_key(|r| (r.height, r.bandwidth)))
}

/// One track's next segments as the manifest offers them, waiting on a live stream for the next refresh.
struct Walker {
    choice: Choice,
    last: i64,
    mpd: watch::Receiver<Arc<Mpd>>,
    shared: Arc<Shared>,
}

impl Walker {
    async fn next(&mut self) -> Option<(Seg, Option<Source>)> {
        loop {
            let mpd = self.mpd.borrow_and_update().clone();
            if let Some(found) = self.choice.next(&mpd, &self.shared, self.last) {
                self.last = found.0.start;
                return Some(found);
            }
            if !mpd.dynamic || self.mpd.changed().await.is_err() {
                return None;
            }
        }
    }
}

/// Tells one generation of a stream's tasks to stop. They stop between two samples, never inside a call to the CDM:
/// the helper's pipe would lose its framing.
#[derive(Clone)]
struct Stop {
    generation: u64,
    current: watch::Receiver<u64>,
}

impl Stop {
    fn stopped(&self) -> bool {
        *self.current.borrow() != self.generation
    }

    async fn wait(&mut self) {
        while !self.stopped() {
            if self.current.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }
}

/// A segment, asked again while a live edge catches up or the network hiccups; none when it is gone for good.
async fn fetch_segment(shared: &Shared, seg: &Seg) -> Option<Vec<u8>> {
    for attempt in 0..6 {
        match shared.fetch(&seg.url, seg.range).await {
            Ok(body) => return Some(body),
            Err(e) if attempt == 5 => {
                log::warn!("relay: decoded stream: {}: {e}", seg.url);
                return None;
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(500)).await,
        }
    }
    None
}

/// A frame for the muxer, `pts` in microseconds from the stream's start; a picture's size and layout.
struct Packet {
    pts: i64,
    data: Vec<u8>,
    picture: Option<(u32, u32, PixelFormat)>,
}

/// An init segment and the track of it a walker follows.
struct Media {
    url: Option<Source>,
    init: Arc<Init>,
    track: u32,
}

async fn media(shared: &Shared, url: Option<Source>, handler: &[u8; 4]) -> Result<Media> {
    let Some((address, range)) = &url else { return Err(drm_error(DrmError::Malformed("a representation without an init segment".into()))) };
    let init = Init::parse(&shared.fetch(address, *range).await?).map_err(drm_error)?;
    let track = init.tracks.iter().find(|t| &t.handler == handler).map(|t| t.id).ok_or_else(|| drm_error(DrmError::Malformed(format!("no {} track in {address}", String::from_utf8_lossy(handler)))))?;
    Ok(Media { url, init: Arc::new(init), track })
}

/// The video track's decoder configuration, and what turns its samples into what the decoder takes.
fn video_config(media: &Media) -> Result<(VideoConfig, Option<AnnexB>)> {
    let track = media.init.track(media.track).expect("the track media() found");
    let sample = track.media.as_ref().ok_or_else(|| drm_error(DrmError::Malformed("a video track without its sample entry".into())))?;
    let scheme = track.entries.first().and_then(Option::as_ref).filter(|e| e.crypto.protected).map(|e| if &e.scheme == b"cbcs" { Scheme::Cbcs } else { Scheme::Cenc });
    let config = VideoConfig::of(sample, scheme).map_err(drm_error)?;
    config.decodable().map_err(drm_error)?;
    let annex_b = (config.codec == Codec::H264).then(|| AnnexB::of(&config.record)).transpose().map_err(drm_error)?;
    Ok((config, annex_b))
}

struct Video {
    shared: Arc<Shared>,
    walker: Walker,
    media: Media,
    config: VideoConfig,
    annex_b: Option<AnnexB>,
    decoder: Box<dyn VideoDecoder>,
    /// After a refusal or a gap, samples wait for the next keyframe.
    keyframe_wanted: bool,
    refused: u32,
    eras: Eras,
    /// The discontinuity sequence of the last segment, none before the first.
    discontinuity: Option<u64>,
}

impl Video {
    /// Itself back once its segments are done, the muxer has gone or `stop` says so.
    async fn run(mut self, out: mpsc::Sender<Packet>, mut stop: Stop) -> Video {
        loop {
            let next = tokio::select! {
                biased;
                () = stop.wait() => return self,
                next = self.walker.next() => next,
            };
            let Some((seg, init)) = next else { break };
            let spliced = self.discontinuity.is_some() && seg.discontinuity != self.discontinuity;
            if init != self.media.url || spliced {
                if !self.drain(&out, &stop).await {
                    return self;
                }
                if let Err(e) = self.switch(init).await {
                    self.shared.fail(e.to_string());
                    return self;
                }
            }
            self.discontinuity = seg.discontinuity;
            let body = tokio::select! {
                biased;
                () = stop.wait() => return self,
                body = fetch_segment(&self.shared, &seg) => body,
            };
            let Some(body) = body else {
                self.keyframe_wanted = true;
                continue;
            };
            match self.segment(&seg, &body, &out, &stop).await {
                Ok(true) => {}
                Ok(false) => return self,
                Err(e) => {
                    self.shared.fail(e.to_string());
                    return self;
                }
            }
        }
        self.drain(&out, &stop).await;
        self
    }

    /// The pictures the decoder still holds, out; false once the muxer has gone or `stop` says so.
    async fn drain(&mut self, out: &mpsc::Sender<Packet>, stop: &Stop) -> bool {
        while !stop.stopped()
            && let Ok(Some(frame)) = self.decoder.decode(None, Vec::new(), 0).await
        {
            if !send(frame, out).await {
                return false;
            }
        }
        !stop.stopped()
    }

    /// Another period's init segment or another discontinuity sequence: a new decoder when the stream's
    /// configuration changed, the same one emptied otherwise.
    async fn switch(&mut self, init: Option<Source>) -> Result<()> {
        if init != self.media.url {
            self.media = media(&self.shared, init, b"vide").await?;
        }
        let (config, annex_b) = video_config(&self.media)?;
        if config == self.config {
            self.decoder.reset().await.map_err(drm_error)?;
        } else {
            self.decoder = self.shared.protection.cdm().open_decoder(config.clone()).await.map_err(drm_error)?;
            self.config = config;
        }
        self.annex_b = annex_b;
        self.keyframe_wanted = true;
        Ok(())
    }

    /// False once the muxer has gone or `stop` says so.
    async fn segment(&mut self, seg: &Seg, body: &[u8], out: &mpsc::Sender<Packet>, stop: &Stop) -> Result<bool> {
        let segment = Segment::parse(body, &self.media.init, 0).map_err(drm_error)?;
        self.shared.protection.license_new(&segment, &self.media.init).await?;
        let protected: HashMap<usize, &Sample> = segment.encrypted.iter().map(|e| (e.offset, &e.sample)).collect();
        let (track, annex_b) = (self.media.track, self.annex_b.clone());
        let timescale = self.media.init.track(track).map_or(1, |t| t.timescale);
        let shift = shift(&self.shared.eras, &mut self.eras, seg, span(seg, &segment, track, timescale));
        for timed in segment.samples.iter().filter(|t| t.track == track) {
            if stop.stopped() {
                return Ok(false);
            }
            if self.keyframe_wanted && !timed.sync {
                continue;
            }
            self.keyframe_wanted = false;
            let mut sample = protected.get(&timed.offset).map(|s| (*s).clone());
            let raw = &body[timed.offset..timed.offset + timed.size];
            let data = match &annex_b {
                Some(annex_b) => annex_b.convert(raw, timed.sync, sample.as_mut()).map_err(drm_error)?,
                None => raw.to_vec(),
            };
            let pts = seg.clock.sample(i128::from(timed.decode) + i128::from(timed.composition), timescale) + shift - self.shared.origin;
            match self.decode(sample, data, pts, stop).await {
                Ok(Some(frame)) => {
                    self.refused = 0;
                    if !send(frame, out).await {
                        return Ok(false);
                    }
                }
                Ok(None) => self.refused = 0,
                Err(DrmError::NoKey { kid }) => {
                    self.fall_back(seg, &kid).await?;
                    return Ok(true);
                }
                Err(e) => {
                    self.refused += 1;
                    if self.refused >= REFUSED_IN_A_ROW {
                        return Err(drm_error(e));
                    }
                    log::warn!("relay: decoded stream: a picture refused: {e}");
                    self.decoder.reset().await.map_err(drm_error)?;
                    self.keyframe_wanted = true;
                }
            }
        }
        Ok(true)
    }

    /// The next lower representation whose key the licence gave, followed from `seg` on, once the decoder stopped
    /// taking `kid`; an error when there is none.
    async fn fall_back(&mut self, seg: &Seg, kid: &str) -> Result<()> {
        if let Some(kid) = nightglass_drm::unhex(kid) {
            self.shared.protection.drop_key(&kid);
        }
        let mpd = self.walker.mpd.borrow().clone();
        let video = || mpd.periods.iter().flat_map(|p| &p.sets).filter(|s| s.kind == Kind::Video).flat_map(|s| &s.reps).filter(|r| !r.segments.is_empty());
        let height = video().find(|r| r.id == self.walker.choice.id).map_or(self.walker.choice.cap, |r| r.height);
        let id = match &self.shared.listing {
            Listing::Dash(_) => {
                let lower = video().filter(|r| r.id != self.walker.choice.id && r.height <= height && self.shared.fits(r)).max_by_key(|r| (r.height, r.bandwidth));
                lower.ok_or_else(|| drm_error(DrmError::NoVideoKey))?.id.clone()
            }
            Listing::Hls { master: (text, url), followed, .. } => {
                let current = lock(followed).first().map(|f| f.url.clone());
                let found = pull_hls::follow(text, url, height, &|variant| Some(variant) != current.as_ref() && self.shared.protection.decodes_variant(variant));
                let Some(variant) = found.into_iter().next().filter(|v| v.kind == Kind::Video && v.height <= height && Some(&v.url) != current.as_ref()) else {
                    return Err(drm_error(DrmError::NoVideoKey));
                };
                let id = format!("0:{}", variant.url);
                if let Some(first) = lock(followed).first_mut() {
                    *first = variant;
                }
                self.shared.latest.send_replace(Arc::new(self.shared.mpd().await?));
                id
            }
        };
        log::warn!("relay: decoded stream: the decoder has no key for {}, now {id}", self.walker.choice.id);
        self.walker.choice.id = id;
        self.walker.last = seg.start - 1001;
        self.keyframe_wanted = true;
        Ok(())
    }

    /// One sample through the decoder, given a few seconds for a key the licence has yet to bring.
    async fn decode(&mut self, sample: Option<Sample>, data: Vec<u8>, pts: i64, stop: &Stop) -> nightglass_drm::Result<Option<Frame>> {
        for _ in 0..20 {
            match self.decoder.decode(sample.clone(), data.clone(), pts).await {
                Err(DrmError::NoKey { .. }) if stop.stopped() => return Ok(None),
                Err(DrmError::NoKey { .. }) => tokio::time::sleep(Duration::from_millis(250)).await,
                other => return other,
            }
        }
        self.decoder.decode(sample, data, pts).await
    }
}

/// False once the muxer has gone. A picture before the stream's start is left out.
async fn send(frame: Frame, out: &mpsc::Sender<Packet>) -> bool {
    if frame.timestamp < 0 {
        return true;
    }
    out.send(Packet { pts: frame.timestamp, picture: Some((frame.width, frame.height, frame.format)), data: frame.data }).await.is_ok()
}

struct Audio {
    shared: Arc<Shared>,
    walker: Walker,
    media: Media,
    eras: Eras,
}

impl Audio {
    /// Itself back once its segments are done, the muxer has gone or `stop` says so.
    async fn run(mut self, out: mpsc::Sender<Packet>, mut stop: Stop) -> Audio {
        loop {
            let next = tokio::select! {
                biased;
                () = stop.wait() => return self,
                next = self.walker.next() => next,
            };
            let Some((seg, init)) = next else { return self };
            if init != self.media.url {
                match media(&self.shared, init, b"soun").await {
                    Ok(media) => self.media = media,
                    Err(e) => {
                        self.shared.fail(e.to_string());
                        return self;
                    }
                }
            }
            let body = tokio::select! {
                biased;
                () = stop.wait() => return self,
                body = fetch_segment(&self.shared, &seg) => body,
            };
            let Some(mut body) = body else { continue };
            let packets = match self.segment(&seg, &mut body).await {
                Ok(packets) => packets,
                Err(e) => {
                    self.shared.fail(e.to_string());
                    return self;
                }
            };
            for packet in packets {
                if stop.stopped() || out.send(packet).await.is_err() {
                    return self;
                }
            }
        }
    }

    async fn segment(&mut self, seg: &Seg, body: &mut [u8]) -> Result<Vec<Packet>> {
        let segment = Segment::parse(body, &self.media.init, 0).map_err(drm_error)?;
        self.shared.protection.license_new(&segment, &self.media.init).await?;
        nightglass_drm::cenc::clear_segment(body, &segment, &**self.shared.protection.cdm()).await.map_err(drm_error)?;
        let timescale = self.media.init.track(self.media.track).map_or(1, |t| t.timescale);
        let shift = shift(&self.shared.eras, &mut self.eras, seg, span(seg, &segment, self.media.track, timescale));
        let packets = segment.samples.iter().filter(|t| t.track == self.media.track).map(|timed| Packet {
            pts: seg.clock.sample(i128::from(timed.decode) + i128::from(timed.composition), timescale) + shift - self.shared.origin,
            data: body[timed.offset..timed.offset + timed.size].to_vec(),
            picture: None,
        });
        Ok(packets.filter(|p| p.pts >= 0).collect())
    }
}

/// The manifest fetched again as often as it asks, for the walkers.
async fn refresh(shared: Arc<Shared>, every: Duration) {
    loop {
        tokio::time::sleep(every).await;
        match shared.mpd().await {
            Ok(fresh) => {
                if shared.latest.send(Arc::new(fresh)).is_err() {
                    return;
                }
            }
            Err(e) => log::warn!("relay: decoded stream: manifest: {e}"),
        }
    }
}

/// The size and layout of a stream's pictures.
type Picture = (u32, u32, PixelFormat);

/// Packets of every track in timestamp order, as Matroska, into `out` for `generation`; the header first, with
/// `index` when the stream is seekable, unless the pipe has it already. Track 1 is the video: once it ends, what the
/// other tracks have ready goes, then the stream ends. Pictures of another size go to a new pipe, after a header of
/// their own. The size and layout of the pictures, once known.
async fn mux(shared: Arc<Shared>, out: Arc<Out>, generation: u64, mut inputs: Vec<mpsc::Receiver<Packet>>, stream: Heading, mut picture: Option<Picture>) -> Option<Picture> {
    let mut pipe = out.pipe();
    let mut heads: Vec<Option<Packet>> = inputs.iter().map(|_| None).collect();
    let mut open = vec![true; inputs.len()];
    loop {
        for (i, input) in inputs.iter_mut().enumerate() {
            if heads[i].is_none() && open[i] && open[0] {
                heads[i] = input.recv().await;
                open[i] = heads[i].is_some();
            }
        }
        let Some(i) = (0..heads.len()).filter(|&i| heads[i].is_some()).min_by_key(|&i| heads[i].as_ref().map(|p| p.pts)) else {
            pipe.finish(generation, lock(&shared.failure).clone());
            return picture;
        };
        let packet = heads[i].take().expect("a head");
        let resized = picture.is_some() && packet.picture.is_some() && packet.picture != picture;
        if resized {
            log::info!("relay: decoded stream: {:?} pictures after {picture:?} ones, in a stream of their own", packet.picture);
            pipe = out.reopen(generation);
        }
        if picture.is_none() || resized {
            let Some((width, height, format)) = packet.picture else { continue };
            picture = packet.picture;
            if !pipe.has_header() {
                let tracks: Vec<Track> = std::iter::once(Track::Video { width, height, format, colour: stream.colour }).chain(stream.audio.iter().cloned()).collect();
                let cues = stream.index.as_ref().map_or(0, |i| i.cues.len());
                if !pipe.push_header(generation, matroska::header(&tracks, stream.index.as_ref()), cues).await {
                    return picture;
                }
            }
        }
        if !pipe.push(generation, matroska::block(i + 1, packet.pts as u64, &packet.data)).await {
            return picture;
        }
    }
}

/// What a stream's header says beyond its pictures' size.
#[derive(Clone)]
struct Heading {
    colour: Colour,
    audio: Vec<Track>,
    index: Option<Index>,
}

/// A stream's tasks, run by generation: a seek stops one and starts the next from a cue.
struct Pipeline {
    shared: Arc<Shared>,
    out: Arc<Out>,
    video: Video,
    audio: Vec<Audio>,
    stream: Heading,
    /// When each cue's segment starts, as the manifest times it.
    cues: Vec<i64>,
    restarts: mpsc::UnboundedReceiver<(u64, usize)>,
}

impl Pipeline {
    async fn run(self) {
        let Pipeline { shared, out, mut video, mut audio, stream, cues, mut restarts } = self;
        let (stopping, current) = watch::channel(0);
        let (mut generation, mut picture) = (0, None);
        loop {
            let stop = Stop { generation, current: current.clone() };
            let mut inputs = Vec::new();
            let (video_out, video_in) = mpsc::channel(PICTURES_AHEAD);
            inputs.push(video_in);
            let running_video = tokio::spawn(video.run(video_out, stop.clone()));
            let mut running_audio = Vec::new();
            for sound in audio {
                let (out, input) = mpsc::channel(256);
                inputs.push(input);
                running_audio.push(tokio::spawn(sound.run(out, stop.clone())));
            }
            let muxing = tokio::spawn(mux(shared.clone(), out.clone(), generation, inputs, stream.clone(), picture));
            let (next, muxed) = match stream.index {
                Some(_) => {
                    let mut next = restarts.recv().await;
                    while let Ok(later) = restarts.try_recv() {
                        next = Some(later);
                    }
                    let _ = stopping.send(next.map_or(u64::MAX, |(g, _)| g));
                    (next, muxing.await)
                }
                None => {
                    let mut muxing = muxing;
                    let muxed = tokio::select! {
                        muxed = &mut muxing => muxed,
                        () = out.gone() => {
                            let _ = stopping.send(u64::MAX);
                            muxing.await
                        }
                    };
                    let _ = stopping.send(u64::MAX);
                    (None, muxed)
                }
            };
            let (Ok(stopped), Ok(muxed)) = (running_video.await, muxed) else { return };
            (video, picture) = (stopped, muxed);
            audio = Vec::new();
            for sound in running_audio {
                let Ok(sound) = sound.await else { return };
                audio.push(sound);
            }
            let Some((fresh, cue)) = next else { return };
            let Some(&at) = cues.get(cue) else { return };
            log::info!("relay: decoded stream: from {} s", (at - cues[0]) / 1_000_000);
            lock(&shared.failure).take();
            if let Err(e) = video.decoder.reset().await {
                shared.fail(e.to_string());
            }
            (video.walker.last, video.keyframe_wanted, video.refused, video.discontinuity) = (at - 1001, true, 0, None);
            for sound in &mut audio {
                let segments = sound.walker.choice.segments(&sound.walker.mpd.borrow(), &shared);
                let start = segments.iter().rev().find(|(s, _)| s.start <= at).or(segments.first()).map_or(at, |(s, _)| s.start);
                sound.walker.last = start - 1001;
            }
            generation = fresh;
        }
    }
}

/// The earliest and the latest a sample of `track` in `segment` shows, in the microseconds `seg`'s clock gives.
fn span(seg: &Seg, segment: &Segment, track: u32, timescale: u32) -> Option<(i64, i64)> {
    let times = segment.samples.iter().filter(|t| t.track == track).map(|t| {
        let at = i128::from(t.decode) + i128::from(t.composition);
        (seg.clock.sample(at, timescale), seg.clock.sample(at + i128::from(t.duration), timescale))
    });
    times.fold(None, |span, (from, to)| Some(span.map_or((from, to), |(first, end): (i64, i64)| (first.min(from), end.max(to)))))
}

/// What to add to the times of `seg`'s samples, showing over `span`, to put them on their playlist's timeline.
fn shift(common: &Mutex<HashMap<u64, i64>>, eras: &mut Eras, seg: &Seg, span: Option<(i64, i64)>) -> i64 {
    match (seg.discontinuity, span) {
        (Some(era), Some(span)) => eras.shift(&mut lock(common), era, seg.start, span),
        _ => 0,
    }
}

/// When the pictures of `segment` show, from the first to the end of the last, in the microseconds its samples are
/// timed in.
async fn earliest(shared: &Shared, (seg, init): &(Seg, Option<Source>)) -> Result<(i64, i64)> {
    let media = media(shared, init.clone(), b"vide").await?;
    let body = fetch_segment(shared, seg).await.ok_or_else(|| IptvError::BadResponse(format!("{}: unavailable", seg.url)))?;
    let segment = Segment::parse(&body, &media.init, 0).map_err(drm_error)?;
    let timescale = media.init.track(media.track).map_or(1, |t| t.timescale);
    span(seg, &segment, media.track, timescale).ok_or_else(|| drm_error(DrmError::Malformed(format!("{}: no video sample", seg.url))))
}

/// The stream at `address` decoded through the CDM, at most `cap` pixels high: the address mpv opens it at.
/// The decoder and the first segments are set up before this returns, so that what fails early fails here.
pub(super) async fn start(session: Arc<Session>, http: Http, protection: Arc<Protection>, address: Address, cap: u32) -> Result<Url> {
    let listing = match address {
        Address::Dash(manifest) => Listing::Dash(manifest),
        Address::Hls(playlist) => {
            let fetched = session.fetch(&http, &playlist, None).await?;
            let text = String::from_utf8_lossy(&fetched.body).into_owned();
            let followed = pull_hls::follow(&text, &fetched.url, cap, &|variant| protection.decodes_variant(variant));
            if followed.is_empty() && !super::hls::variants(&text, &fetched.url).is_empty() {
                return Err(drm_error(DrmError::NoVideoKey));
            }
            if followed.is_empty() {
                return Err(IptvError::BadResponse(format!("{playlist}: no variant to play")));
            }
            Listing::Hls { master: (text, fetched.url), followed: Mutex::new(followed), known: Mutex::default() }
        }
    };
    let placeholder = Arc::new(Mpd { dynamic: false, refresh: None, periods: Vec::new() });
    let mut shared = Shared { session, http, protection, listing, origin: 0, eras: Mutex::default(), failure: Mutex::default(), latest: watch::channel(placeholder).0 };
    let mpd = shared.mpd().await?;
    let period = mpd.periods.iter().rev().find(|p| p.sets.iter().any(|s| s.kind == Kind::Video && s.reps.iter().any(|r| !r.segments.is_empty())));
    let Some(period) = period else { return Err(drm_error(DrmError::Unsupported("a stream whose video Widevine decodes, not addressed by SegmentTemplate".into()))) };
    let video_reps = || period.sets.iter().filter(|s| s.kind == Kind::Video).flat_map(|s| &s.reps).filter(|r| !r.segments.is_empty());
    for rep in video_reps().filter(|r| r.kid.is_none()) {
        if let Some(init) = &rep.init {
            shared.protection.learn(&shared.session, &shared.http, &track_key(init), init).await;
        }
    }
    let rep = pick_video(video_reps().filter(|r| shared.fits(r)), cap).ok_or_else(|| drm_error(DrmError::NoVideoKey))?;
    let video_choice = Choice { kind: Kind::Video, id: rep.id.clone(), lang: None, cap };
    let video_media = media(&shared, rep.init.clone(), b"vide").await?;
    let (config, annex_b) = video_config(&video_media)?;
    let decoder = shared.protection.cdm().open_decoder(config.clone()).await.map_err(drm_error)?;
    let colour = config.colour;
    let segments = video_choice.segments(&mpd, &shared);
    let first = if mpd.dynamic { segments.len().saturating_sub(LIVE_DELAY) } else { 0 };
    let begin = segments[first].0.start;
    let cues: Vec<i64> = segments[first..].iter().map(|(s, _)| s.start).collect();
    let index = (!mpd.dynamic).then(|| Index {
        duration: segments.last().map_or(0, |(s, _)| s.start + s.duration - begin).max(0) as u64,
        cues: cues.iter().map(|c| (c - begin).max(0) as u64).collect(),
    });
    let mut video_eras = Eras::default();
    shared.origin = match shared.listing {
        Listing::Dash(_) => segments[first].0.start,
        Listing::Hls { .. } => {
            let span = earliest(&shared, &segments[first]).await?;
            span.0 + shift(&shared.eras, &mut video_eras, &segments[first].0, Some(span))
        }
    };
    log::info!("relay: decoded stream: {} ({}p, {:?}, {}) through the CDM's decoder", rep.id, rep.height, config.codec, config.format);

    let mut audio = Vec::new();
    for set in period.sets.iter().filter(|s| s.kind == Kind::Audio) {
        let Some(rep) = set.reps.iter().filter(|r| !r.segments.is_empty() && shared.fits(r)).max_by_key(|r| r.bandwidth) else { continue };
        let found = match media(&shared, rep.init.clone(), b"soun").await {
            Ok(found) => found,
            Err(e) => {
                log::warn!("relay: decoded stream: sound {}: {e}", rep.id);
                continue;
            }
        };
        let Some(sample) = found.init.track(found.track).and_then(|t| t.media.clone()) else { continue };
        let Some((codec, private)) = Track::audio_codec(&sample.format, &sample.config) else {
            log::warn!("relay: decoded stream: sound {} in {} left out", rep.id, String::from_utf8_lossy(&sample.format));
            continue;
        };
        let choice = Choice { kind: Kind::Audio, id: rep.id.clone(), lang: set.lang.clone(), cap };
        let track = Track::Audio { codec, private, channels: sample.channels, rate: sample.rate, language: set.lang.clone(), name: set.label.clone(), default: set.main };
        audio.push((choice, found, track));
    }
    let first_default = audio.iter().position(|(_, _, t)| matches!(t, Track::Audio { default: true, .. })).unwrap_or(0);
    for (i, (_, _, track)) in audio.iter_mut().enumerate() {
        if let Track::Audio { default, .. } = track {
            *default = i == first_default;
        }
    }

    shared.latest.send_replace(Arc::new(mpd));
    let shared = Arc::new(shared);
    let mpd_receiver = shared.latest.subscribe();
    let mut refreshing = JoinSet::new();
    let walker = |choice: Choice, last: i64| Walker { choice, last, mpd: mpd_receiver.clone(), shared: shared.clone() };
    let video = Video { shared: shared.clone(), walker: walker(video_choice, begin - 1001), media: video_media, config, annex_b, decoder, keyframe_wanted: true, refused: 0, eras: video_eras, discontinuity: None };
    let mut sounds = Vec::new();
    let mut audio_tracks = Vec::new();
    for (choice, media, track) in audio {
        let segments = choice.segments(&mpd_receiver.borrow(), &shared);
        let start = segments.iter().rev().find(|(s, _)| s.start <= begin).or(segments.first()).map_or(begin, |(s, _)| s.start);
        sounds.push(Audio { shared: shared.clone(), walker: walker(choice, start - 1001), media, eras: Eras::default() });
        audio_tracks.push(track);
    }
    let every = mpd_receiver.borrow().refresh.map_or(Duration::from_secs(2), |r| Duration::from_micros(r.clamp(1_000_000, 10_000_000) as u64));
    if mpd_receiver.borrow().dynamic {
        refreshing.spawn(refresh(shared.clone(), every));
    }

    let (restart, restarts) = mpsc::unbounded_channel();
    let token = Uuid::new_v4().simple().to_string();
    let pipe = Arc::new(Pipe::new(index.is_some().then_some(restart)));
    register(&token, pipe.clone());
    let out = Arc::new(Out { token: token.clone(), pipe: Mutex::new(pipe) });
    let pipeline = Pipeline { shared, out, video, audio: sounds, stream: Heading { colour, audio: audio_tracks, index }, cues, restarts };
    tokio::spawn(async move {
        pipeline.run().await;
        refreshing.abort_all();
    });
    Url::parse(&format!("{SCHEME}://{token}")).map_err(|e| IptvError::Drm(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_decode_smaller_than_the_full_player() {
        assert_eq!(height_cap(None), 1080);
        assert_eq!(height_cap(Some(400)), 540);
        assert_eq!(height_cap(Some(540)), 540);
        assert_eq!(height_cap(Some(700)), 720);
        assert_eq!(height_cap(Some(2000)), 720);
    }

    #[test]
    fn the_pipe_hands_its_blocks_over_in_order_then_ends() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let pipe = Arc::new(Pipe::new(None));
        runtime.block_on(async {
            assert!(pipe.push(0, vec![1, 2, 3]).await);
            assert!(pipe.push(0, vec![4]).await);
        });
        pipe.finish(0, None);
        let mut buf = [0; 2];
        assert_eq!((pipe.read(&mut buf).unwrap(), buf), (2, [1, 2]));
        assert_eq!(pipe.read(&mut buf).unwrap(), 1);
        assert_eq!(pipe.read(&mut buf).unwrap(), 1);
        assert_eq!(pipe.read(&mut buf).unwrap(), 0, "the end");
        pipe.close();
        assert!(!runtime.block_on(pipe.push(0, vec![5])), "nobody reads any more");
    }

    const SPLICED: &str = "#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-TARGETDURATION:7\n#EXT-X-DISCONTINUITY-SEQUENCE:12\n#EXT-X-MAP:URI=\"main.mp4\"\n#EXTINF:5.76,\nm1.m4s\n#EXTINF:5.76,\nm2.m4s\n#EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"ad.mp4\"\n#EXTINF:6.12,\na1.m4s\n#EXTINF:5.36,\na2.m4s\n#EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"main.mp4\"\n#EXTINF:5.76,\nm3.m4s\n#EXT-X-DISCONTINUITY\n#EXTINF:5.76,\nz1.m4s\n#EXT-X-ENDLIST\n";

    /// For each discontinuity sequence of `SPLICED`: where the pictures' and the sound's media times start, and how
    /// much longer than listed its last segment runs, in microseconds. Back 611 s, sound 1.2 s off the pictures,
    /// forward 705 s, overlong by 40 ms, back to zero.
    const MEDIA: [(i64, i64, i64); 4] = [(1_000_000_000, 999_990_000, 0), (400_000_000, 401_200_000, 0), (1_105_000_000, 1_105_000_000, 40_000), (0, 0, 0)];

    /// One track's samples, `tick` long in `timescale`, cut along the playlist's segments.
    fn cut(segments: &[(u64, Seg, Source)], track: u32, timescale: u32, tick: u32, sound: bool) -> Vec<Segment> {
        let ticks = |micros: i64| (i128::from(micros) * i128::from(timescale) / 1_000_000) as u64;
        let mut cut = Vec::new();
        let mut at = 0;
        for (i, (_, seg, _)) in segments.iter().enumerate() {
            let era = seg.discontinuity.unwrap();
            let (pictures, sound_start, longer) = MEDIA[(era - 12) as usize];
            let media = if sound { sound_start } else { pictures };
            let era_start = segments.iter().find(|(_, s, _)| s.discontinuity == Some(era)).unwrap().1.start;
            if i == 0 || segments[i - 1].1.discontinuity != Some(era) {
                at = ticks(media);
            }
            let last = segments.get(i + 1).is_none_or(|(_, s, _)| s.discontinuity != Some(era));
            let end = ticks(media + seg.start + seg.duration - era_start + if last { longer } else { 0 });
            let mut samples = Vec::new();
            while at < end {
                samples.push(nightglass_drm::mp4::Timed { track, offset: 0, size: 0, decode: at, composition: 0, duration: tick, sync: true });
                at += u64::from(tick);
            }
            cut.push(Segment { samples, ..Segment::default() });
        }
        cut
    }

    /// The cluster timestamps of each track in a Matroska stream of blocks.
    fn timestamps(mut stream: &[u8]) -> [Vec<u64>; 2] {
        fn vint(bytes: &[u8]) -> (u64, usize) {
            let length = bytes[0].leading_zeros() as usize + 1;
            let first = u64::from(bytes[0]) & (0xFF >> length);
            (bytes[1..length].iter().fold(first, |v, &b| v << 8 | u64::from(b)), length)
        }
        let mut found = [Vec::new(), Vec::new()];
        while !stream.is_empty() {
            assert_eq!(stream[..4], [0x1F, 0x43, 0xB6, 0x75]);
            let (size, n) = vint(&stream[4..]);
            let cluster = &stream[4 + n..4 + n + size as usize];
            assert_eq!(cluster[0], 0xE7);
            let (length, n) = vint(&cluster[1..]);
            let time = cluster[1 + n..1 + n + length as usize].iter().fold(0u64, |v, &b| v << 8 | u64::from(b));
            let block = &cluster[1 + n + length as usize..];
            assert_eq!(block[0], 0xA3);
            let (_, n) = vint(&block[1..]);
            let (track, _) = vint(&block[1 + n..]);
            found[track as usize - 1].push(time);
            stream = &stream[4 + n + size as usize..];
        }
        found
    }

    #[test]
    fn spliced_sequences_play_on_one_monotonic_timeline_with_the_sound_in_step() {
        let segments = pull_hls::playlist(SPLICED, &Url::parse("https://cdn.test/v.m3u8").unwrap(), 0, &HashMap::new()).unwrap().segments;
        let (pictures, sound) = (cut(&segments, 1, 90_000, 3_600, false), cut(&segments, 2, 48_000, 1_024, true));
        let common = Mutex::default();
        let (mut video, mut audio) = (Eras::default(), Eras::default());
        let mut packets = Vec::new();
        let mut firsts = Vec::new();
        let mut origin = None;
        for (i, (_, seg, _)) in segments.iter().enumerate() {
            let mut first = [0; 2];
            for (n, (track, eras, timescale)) in [(&pictures[i], &mut video, 90_000), (&sound[i], &mut audio, 48_000)].into_iter().enumerate() {
                let span = span(seg, track, n as u32 + 1, timescale);
                let shift = shift(&common, eras, seg, span);
                let origin = *origin.get_or_insert(span.unwrap().0 + shift);
                let times: Vec<i64> = track.samples.iter().map(|t| seg.clock.sample(i128::from(t.decode), timescale) + shift - origin).filter(|&pts| pts >= 0).collect();
                first[n] = times[0];
                packets.extend(times.into_iter().map(|pts| (pts, n + 1)));
            }
            firsts.push(first);
        }
        let starts: Vec<i64> = firsts.iter().map(|[v, _]| *v).collect();
        assert_eq!(starts, vec![0, 5_760_000, 11_520_000, 17_640_000, 23_000_000, 28_800_000], "each sequence where its playlist puts it, the last after the overlong one ends");
        for (i, [v, a]) in firsts.iter().enumerate() {
            assert!((v - a).abs() < 50_000, "segment {i}: pictures at {v}, sound at {a}");
        }
        packets.sort();
        let stream: Vec<u8> = packets.iter().flat_map(|&(pts, track)| matroska::block(track, pts as u64, &[0])).collect();
        for (track, times) in timestamps(&stream).iter().enumerate() {
            let steps: Vec<u64> = times.windows(2).map(|w| w[1].saturating_sub(w[0])).collect();
            assert!(times.windows(2).all(|w| w[1] > w[0]), "track {}: monotonic", track + 1);
            assert!(steps.iter().all(|&s| s <= 40_000 + 50_000), "track {}: no hole across a splice: {:?}", track + 1, steps.iter().max());
        }

        let replayed = shift(&common, &mut video, &segments[3].1, span(&segments[3].1, &pictures[3], 1, 90_000));
        assert_eq!(pictures[3].samples[0].decode as i64 * 1_000_000 / 90_000 + replayed, 17_640_000, "a seek back finds a sequence where it was");
        let (fresh, mut unseen) = (Mutex::default(), Eras::default());
        let z1 = &segments[5].1;
        let jumped = shift(&fresh, &mut unseen, z1, span(z1, &pictures[5], 1, 90_000));
        assert_eq!(jumped, z1.start, "a seek into a sequence never played puts it at its cue");
    }

    #[test]
    fn a_cancelled_read_gives_up() {
        lock(&STREAMS).insert("t".into(), Arc::new(Pipe::new(None)));
        let stream = open_stream("nightglass-cdm://t").unwrap();
        assert!(open_stream("nightglass-cdm://t").is_none(), "one reader");
        stream.cancel();
        assert_eq!(stream.read(&mut [0; 4]).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    }
}
