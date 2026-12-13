//! Protected playbacks: the licence obtained before the player starts, then manifests served without protection
//! and segments served decrypted, so that the player sees an ordinary clear stream.

use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::header::{CONTENT_RANGE, CONTENT_TYPE, HeaderValue};
use hyper::{Response, StatusCode};
use nightglass_drm::cenc::{self, Cdm};
use nightglass_drm::client::{Backend, Helper};
use nightglass_drm::mp4::{self, Index, Init, Segment};
use nightglass_drm::protocol::{Key, MessageKind, Scheme};
use nightglass_drm::pssh::{Pssh, WIDEVINE};
use nightglass_drm::{DrmError, Exchange, hex};
use url::Url;
use uuid::Uuid;

use super::dash::{Addressing, Manifest, Rep, Source};
use super::decoded;
use super::hls::{self, Named};
use super::{Body, Fetch, RelayServer, Session, Urls, lock, status};
use crate::{BoxFuture, Config, Decryptor, Http, IptvError, LicenseKind, LicenseRequest, Media, Playback, Provider, Result, Track, widevine};

/// How long a licence server may take to answer, through the plugin.
const LICENSE_TIMEOUT: Duration = Duration::from_secs(30);

/// The CDM helper next to the app's executable.
pub fn widevine_helper() -> PathBuf {
    helper_in(std::env::current_exe().ok().as_deref().and_then(Path::parent))
}

/// `nightglass-widevine` as the app ships it (a Tauri sidecar), or `nightglass-cdm` as Cargo builds it.
fn helper_in(dir: Option<&Path>) -> PathBuf {
    let named = |name: &str| {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        dir.map_or_else(|| PathBuf::from(&file), |d| d.join(&file))
    };
    let shipped = named("nightglass-widevine");
    if shipped.exists() { shipped } else { named("nightglass-cdm") }
}

impl Decryptor for RelayServer {
    fn open<'a>(&'a self, cdm: &'a widevine::Cdm, provider: Arc<dyn Provider>, config: Config, playback: Playback, shown: Option<u32>) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(self.open_widevine(provider, config, playback, &cdm.library, shown))
    }
}

/// What a protected address became.
enum Opened {
    Relayed(Url),
    /// A stream whose video the CDM only releases decoded, and the session to fetch it with.
    Decoded(decoded::Address, Arc<Session>),
}

fn drm_error(e: DrmError) -> IptvError {
    IptvError::Drm(e.to_string())
}

impl RelayServer {
    /// `playback` played through Google's Widevine CDM at `library`, hosted by `widevine_helper()`: the licence is
    /// obtained through `provider.license` before this returns, and the playback that comes back plays clear from
    /// 127.0.0.1 (`Playback::player_url`), or decoded by the CDM from a `nightglass-cdm://` address when its video
    /// is only released that way, decoded no taller than suits a picture `shown` pixels high (none: the full player).
    pub async fn open_widevine(&self, provider: Arc<dyn Provider>, config: Config, playback: Playback, library: &Path, shown: Option<u32>) -> Result<Playback> {
        let helper = Helper::start(&Backend::native(widevine_helper(), library)).await.map_err(drm_error)?;
        helper.initialize().await.map_err(drm_error)?;
        if let Some(certificate) = playback.drm.as_ref().and_then(|d| d.certificate.clone()) {
            helper.set_server_certificate(certificate).await.map_err(drm_error)?;
        }
        self.open_protected_shown(provider, config, playback, Arc::new(helper), shown).await
    }

    /// `playback`, whose `drm` is set, decrypted by `cdm`.
    pub async fn open_protected(&self, provider: Arc<dyn Provider>, config: Config, playback: Playback, cdm: Arc<dyn Cdm>) -> Result<Playback> {
        self.open_protected_shown(provider, config, playback, cdm, None).await
    }

    /// `open_protected`, for a picture `shown` pixels high.
    pub async fn open_protected_shown(&self, provider: Arc<dyn Provider>, config: Config, playback: Playback, cdm: Arc<dyn Cdm>, shown: Option<u32>) -> Result<Playback> {
        let port = *self.0.port.get_or_try_init(|| self.listen()).await?;
        let drm = playback.drm.clone().ok_or_else(|| IptvError::Drm("the playback is not protected".into()))?;
        let protection = Arc::new(Protection::new(cdm, exchange(provider.clone(), config.clone(), playback.url.clone(), drm.context.clone())));
        let given = drm.pssh.as_deref().map(|p| Pssh::parse(p).unwrap_or_else(|_| Pssh::new(WIDEVINE, p)));
        let url = match self.open_one(&provider, &config, &playback, playback.url.clone(), &protection, port, given.as_ref()).await? {
            Opened::Relayed(url) => url,
            Opened::Decoded(address, session) => {
                if !playback.tracks.is_empty() {
                    log::warn!("widevine: the playback's own tracks are left out of a stream the CDM decodes");
                }
                let url = decoded::start(session, self.0.http.clone(), protection, address, decoded::height_cap(shown)).await?;
                return Ok(Playback { url, tracks: Vec::new(), headers: HashMap::new(), relay: None, chapters: playback.chapters, drm: None });
            }
        };
        let mut tracks = Vec::with_capacity(playback.tracks.len());
        for track in &playback.tracks {
            let url = match self.open_one(&provider, &config, &playback, track.url.clone(), &protection, port, given.as_ref()).await? {
                Opened::Relayed(url) => url,
                Opened::Decoded(..) => return Err(IptvError::Drm("a separate track whose video only Widevine's decoder releases".into())),
            };
            tracks.push(Track { url, ..track.clone() });
        }
        protection.check()?;
        Ok(Playback { url, tracks, headers: HashMap::new(), relay: None, chapters: playback.chapters, drm: None })
    }

    #[allow(clippy::too_many_arguments)]
    async fn open_one(&self, provider: &Arc<dyn Provider>, config: &Config, playback: &Playback, url: Url, protection: &Arc<Protection>, port: u16, given: Option<&Pssh>) -> Result<Opened> {
        let session = Arc::new(Session {
            provider: provider.clone(),
            config: config.clone(),
            headers: playback.headers.clone().into_iter().collect(),
            relay: playback.relay.clone().unwrap_or_default(),
            urls: Mutex::default(),
            used: Mutex::new(Instant::now()),
            protected: Some(Protected { protection: protection.clone(), resources: Mutex::default() }),
            dates: Mutex::default(),
            clock: Mutex::default(),
            pooling: None,
        });
        let http = &self.0.http;
        let fetched = session.fetch(http, &url, None).await?;
        let text = String::from_utf8_lossy(&fetched.body);
        let (resource, extension) = match Manifest::parse(&text, &fetched.url) {
            Some(manifest) => {
                protection.remember(&manifest.reps);
                let mut pssh: Vec<Pssh> = given.cloned().into_iter().collect();
                if pssh.is_empty() {
                    pssh = manifest.pssh.clone();
                }
                if pssh.is_empty() {
                    pssh = protection.pssh_of_inits(&session, http, manifest.reps.iter().filter_map(|r| r.init.clone())).await?;
                }
                for rep in manifest.reps.iter().filter(|r| r.video && r.kid.is_none()) {
                    if let Some(init) = &rep.init {
                        protection.learn(&session, http, &rep.track, init).await;
                    }
                }
                protection.video_of_inits(&session, http, manifest.reps.iter().filter(|r| r.video && protection.kid(r).is_some()).filter_map(|r| r.init.clone()).take(1)).await;
                protection.license_all(&pssh).await?;
                if protection.probe_video(&manifest.reps).await? {
                    return Ok(Opened::Decoded(decoded::Address::Dash(url), session));
                }
                (Resource::Manifest(url), "mpd")
            }
            None if hls::is_playlist(&text) => {
                let mut pssh: Vec<Pssh> = given.cloned().into_iter().collect();
                pssh.extend(hls::widevine_pssh(&text));
                let listed = hls::variants(&text, &fetched.url);
                let (mut variants, mut medias) = (Vec::with_capacity(listed.len()), Vec::with_capacity(listed.len().max(1)));
                if listed.is_empty() {
                    medias.push((text.to_string(), fetched.url.clone()));
                }
                let fetches = listed.iter().map(|variant| session.fetch(http, variant, None));
                let mut failure = None;
                for (variant, fetched) in listed.iter().zip(futures_util::future::join_all(fetches).await) {
                    match fetched {
                        Ok(fetched) => {
                            let text = String::from_utf8_lossy(&fetched.body).into_owned();
                            pssh.extend(hls::widevine_pssh(&text));
                            variants.push(variant.clone());
                            medias.push((text, fetched.url));
                        }
                        Err(e) => failure = Some(e),
                    }
                }
                let Some(media) = medias.first() else { return Err(failure.unwrap_or_else(|| IptvError::BadResponse(format!("{url}: no variant to play")))) };
                hls::rewrite(&media.0, &media.1, &mut |_| media.1.clone(), &|_| true).map_err(drm_error)?;
                let inits = hls::maps(&media.0, &media.1);
                if pssh.is_empty() {
                    pssh = protection.pssh_of_inits(&session, http, inits.clone().into_iter()).await?;
                }
                let mut video = protection.video_of_inits(&session, http, inits.into_iter().take(1)).await;
                if !variants.is_empty() {
                    video = protection.variant_reps(&session, http, variants.iter().zip(&medias)).await;
                }
                protection.license_all(&pssh).await?;
                if protection.probe_video(&video).await? {
                    return Ok(Opened::Decoded(decoded::Address::Hls(url), session));
                }
                (Resource::Manifest(url), "m3u8")
            }
            None => (Resource::Plain(url), ""),
        };
        let token = Uuid::new_v4().simple().to_string();
        let local = session.local_resource(port, &token, &resource, extension);
        self.serve(token, super::Served::Relayed(session));
        Ok(Opened::Relayed(local))
    }
}

/// The licence exchange through `provider`, and where the plugin's own error lands when it fails: that says more
/// than "the licence failed".
fn exchange(provider: Arc<dyn Provider>, config: Config, url: Url, context: String) -> (Exchange, Arc<Mutex<Option<IptvError>>>) {
    let refused = Arc::new(Mutex::new(None));
    let slot = refused.clone();
    let exchange: Exchange = Arc::new(move |kind, challenge| {
        let (provider, config, slot) = (provider.clone(), config.clone(), slot.clone());
        let request = LicenseRequest {
            kind: match kind {
                MessageKind::LicenseRenewal => LicenseKind::Renewal,
                MessageKind::LicenseRelease => LicenseKind::Release,
                MessageKind::CertificateRequest => LicenseKind::Certificate,
                MessageKind::LicenseRequest | MessageKind::IndividualizationRequest => LicenseKind::Request,
            },
            challenge,
            url: url.clone(),
            context: context.clone(),
        };
        Box::pin(async move {
            let answer = match tokio::time::timeout(LICENSE_TIMEOUT, provider.license(&config, &request)).await {
                Ok(answer) => answer,
                Err(_) => Err(IptvError::Drm(format!("no licence after {} s", LICENSE_TIMEOUT.as_secs()))),
            };
            answer.map_err(|e| {
                let message = e.to_string();
                *lock(&slot) = Some(e);
                DrmError::License(message)
            })
        })
    });
    (exchange, refused)
}

/// What a protected session's addresses stand for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Resource {
    /// Rewritten on every request: a live manifest changes.
    Manifest(Url),
    /// A representation's segments, which the player names relative to it.
    Base { url: Url, track: String },
    /// One segment, or the init segment, of a track.
    Segment { url: Url, range: Option<(u64, u64)>, track: String },
    /// Passed on as it is: subtitles, anything not protected.
    Plain(Url),
}

pub(super) struct Protected {
    protection: Arc<Protection>,
    resources: Mutex<Urls<Resource>>,
}

/// The keys of one playback, shared by its tracks.
pub(super) struct Protection {
    cdm: Arc<dyn Cdm>,
    exchange: Exchange,
    /// The plugin's own error, when the licence exchange failed: it says more than "the licence failed".
    refused: Arc<Mutex<Option<IptvError>>>,
    licensed: tokio::sync::Mutex<HashSet<Vec<u8>>>,
    probed: Mutex<HashSet<Vec<u8>>>,
    /// Keys the CDM only decrypts in its own decoder, with the error that says so: for every sample, or for video.
    decode_only: Mutex<HashMap<Vec<u8>, DrmError>>,
    video_refused: Mutex<HashMap<Vec<u8>, DrmError>>,
    sources: Mutex<HashMap<String, Source>>,
    /// The key of each video representation, init segment or HLS variant whose manifest doesn't name it, as its
    /// init segment says; none when that can't be read.
    kids: Mutex<HashMap<String, Option<[u8; 16]>>>,
    /// Keys the CDM's decoder stopped taking during playback.
    dropped: Mutex<HashSet<Vec<u8>>>,
    inits: Mutex<HashMap<String, Arc<Init>>>,
    indexes: Mutex<HashMap<String, Index>>,
    /// The stream's, as its first protected video init segment says: Google's CDM holds a key to the scheme of the
    /// first sample it decrypts with it, so the probes must use the stream's.
    scheme: Mutex<Scheme>,
}

impl Protection {
    fn new(cdm: Arc<dyn Cdm>, (exchange, refused): (Exchange, Arc<Mutex<Option<IptvError>>>)) -> Self {
        Protection {
            cdm,
            exchange,
            refused,
            licensed: Default::default(),
            probed: Default::default(),
            scheme: Mutex::new(Scheme::Cenc),
            decode_only: Default::default(),
            video_refused: Default::default(),
            sources: Default::default(),
            kids: Default::default(),
            dropped: Default::default(),
            inits: Default::default(),
            indexes: Default::default(),
        }
    }

    fn error(&self, e: DrmError) -> IptvError {
        match e {
            DrmError::License(_) => lock(&self.refused).take().unwrap_or_else(|| drm_error(e)),
            e => drm_error(e),
        }
    }

    fn remember(&self, reps: &[Rep]) {
        let mut sources = lock(&self.sources);
        for rep in reps {
            if let Some(init) = &rep.init {
                sources.insert(rep.track.clone(), init.clone());
            }
        }
    }

    /// The first `pssh` the licence needs: the others only when they name keys not had yet.
    async fn license_all(&self, pssh: &[Pssh]) -> Result<()> {
        let mut widevine = pssh.iter().filter(|p| p.is_widevine());
        let Some(first) = widevine.next() else {
            return Err(drm_error(DrmError::Unsupported("no Widevine pssh in the stream".into())));
        };
        self.license(first).await?;
        for p in widevine {
            let known = self.cdm.keys();
            let kids = p.kids();
            if !kids.is_empty() && kids.iter().all(|k| known.iter().any(|known| known.kid == k)) {
                continue;
            }
            if let Err(e) = self.license(p).await {
                log::warn!("widevine: another pssh of the stream: {e}");
            }
        }
        Ok(())
    }

    async fn license(&self, pssh: &Pssh) -> Result<()> {
        let mut licensed = self.licensed.lock().await;
        if licensed.contains(&pssh.bytes) {
            return Ok(());
        }
        self.cdm.license(pssh.clone(), self.exchange.clone()).await.map_err(|e| self.error(e))?;
        licensed.insert(pssh.bytes.clone());
        drop(licensed);
        self.probe().await;
        Ok(())
    }

    /// Keys the CDM holds but only decrypts in its own decoder, found by trying each new usable key once.
    async fn probe(&self) {
        let fresh: Vec<Vec<u8>> = self.cdm.keys().into_iter().filter(Key::usable).map(|k| k.kid).filter(|k| lock(&self.probed).insert(k.clone())).collect();
        let scheme = *lock(&self.scheme);
        for kid in fresh {
            if let Err(e @ (DrmError::SecureDecodeRequired { .. } | DrmError::DecoderOnly { .. })) = self.cdm.probe(&kid, false, scheme).await {
                lock(&self.decode_only).insert(kid, e);
            }
        }
    }

    /// The keys of the video representations tried with a video-shaped sample: an error when the licence gave
    /// none of them, or none of them can play here, true when they can only through the CDM's own decoder.
    async fn probe_video(&self, reps: &[Rep]) -> Result<bool> {
        let video: Vec<(&Rep, [u8; 16])> = reps.iter().filter(|r| r.video).filter_map(|r| self.kid(r).map(|k| (r, k))).collect();
        if video.is_empty() {
            return Ok(false);
        }
        let licensed: Vec<(&Rep, [u8; 16])> = video.into_iter().filter(|(_, k)| self.licensed(k)).collect();
        if licensed.is_empty() {
            return Err(drm_error(DrmError::NoVideoKey));
        }
        let mut kids: Vec<[u8; 16]> = licensed.iter().map(|(_, k)| *k).collect();
        kids.dedup();
        let scheme = *lock(&self.scheme);
        for kid in &kids {
            if !self.playable(kid) || lock(&self.video_refused).contains_key(&kid[..]) {
                continue;
            }
            if let Err(e @ (DrmError::SecureDecodeRequired { .. } | DrmError::DecoderOnly { .. })) = self.cdm.probe(kid, true, scheme).await {
                lock(&self.video_refused).insert(kid.to_vec(), e);
            }
        }
        if licensed.iter().any(|(r, _)| self.keep(r)) {
            return Ok(false);
        }
        let refused = kids.iter().find_map(|k| lock(&self.video_refused).get(&k[..]).or(lock(&self.decode_only).get(&k[..])).cloned());
        match refused {
            Some(DrmError::DecoderOnly { .. }) if self.cdm.decodes() => Ok(true),
            Some(e) => Err(drm_error(e)),
            None => self.check().map(|_| false),
        }
    }

    pub(super) fn cdm(&self) -> &Arc<dyn Cdm> {
        &self.cdm
    }

    /// Whether the licence gave `kid` and the CDM still takes it.
    pub(super) fn licensed(&self, kid: &[u8]) -> bool {
        self.cdm.keys().iter().any(|k| k.kid == kid && k.usable()) && !lock(&self.dropped).contains(kid)
    }

    /// `kid` is no longer taken, whatever the CDM says of it.
    pub(super) fn drop_key(&self, kid: &[u8]) {
        lock(&self.dropped).insert(kid.to_vec());
    }

    fn playable(&self, kid: &[u8]) -> bool {
        self.licensed(kid) && !lock(&self.decode_only).contains_key(kid)
    }

    /// A representation's key: the manifest's, or its init segment's.
    fn kid(&self, rep: &Rep) -> Option<[u8; 16]> {
        rep.kid.or_else(|| self.known(&rep.track))
    }

    /// The key learned for `name`: a track, an init segment or an HLS variant.
    pub(super) fn known(&self, name: &str) -> Option<[u8; 16]> {
        lock(&self.kids).get(name).copied().flatten()
    }

    /// Whether a representation can play: its key, when it is known, is one decrypted here.
    fn keep(&self, rep: &Rep) -> bool {
        self.kid(rep).is_none_or(|k| self.playable(&k) && !(rep.video && lock(&self.video_refused).contains_key(&k[..])))
    }

    /// Whether the variant at `url` can play decrypted here: its key, when it is known, is.
    fn keep_variant(&self, url: &Url) -> bool {
        self.known(url.as_str()).is_none_or(|k| self.playable(&k) && !lock(&self.video_refused).contains_key(&k[..]))
    }

    /// Whether the variant at `url` can play through the CDM's decoder: the licence gave its key, when it is known.
    pub(super) fn decodes_variant(&self, url: &Url) -> bool {
        self.known(url.as_str()).is_none_or(|k| self.licensed(&k))
    }

    /// The key of the protected video track of the init segment at `source`, read once and remembered as `name`'s
    /// too.
    pub(super) async fn learn(&self, session: &Session, http: &Http, name: &str, source: &Source) -> Option<[u8; 16]> {
        let key = track_key(source);
        let cached = lock(&self.kids).get(&key).copied();
        let kid = match cached {
            Some(kid) => kid,
            None => {
                let kid = match session.fetch(http, &source.0, source.1).await {
                    Ok(fetched) => Init::parse(&fetched.body).ok().and_then(|init| video_kid(&init)),
                    Err(_) => None,
                };
                lock(&self.kids).insert(key, kid);
                kid
            }
        };
        lock(&self.kids).insert(name.to_string(), kid);
        kid
    }

    /// An error unless some key can be decrypted here.
    fn check(&self) -> Result<()> {
        let keys = self.cdm.keys();
        if keys.iter().any(|k| self.playable(&k.kid)) {
            return Ok(());
        }
        if let Some(e) = lock(&self.decode_only).values().next() {
            return Err(drm_error(e.clone()));
        }
        let statuses: Vec<String> = keys.iter().map(|k| format!("{}: {}", hex(&k.kid), k.status_name())).collect();
        Err(drm_error(DrmError::NoUsableKey(if statuses.is_empty() { "none".into() } else { statuses.join(", ") })))
    }

    /// The Widevine `pssh` of the first of `inits` that has one.
    async fn pssh_of_inits(&self, session: &Session, http: &Http, inits: impl Iterator<Item = Source>) -> Result<Vec<Pssh>> {
        for (url, range) in inits {
            let fetched = session.fetch(http, &url, range).await?;
            let found: Vec<Pssh> = Init::parse(&fetched.body).map(|i| i.pssh).unwrap_or_default().into_iter().filter(Pssh::is_widevine).collect();
            if !found.is_empty() {
                return Ok(found);
            }
        }
        Ok(Vec::new())
    }

    /// The protected video tracks of these init segments, as representations to probe, the stream's scheme taken
    /// from the first; none when one can't be read.
    async fn video_of_inits(&self, session: &Session, http: &Http, inits: impl Iterator<Item = Source>) -> Vec<Rep> {
        let mut reps = Vec::new();
        for (url, range) in inits {
            let Ok(fetched) = session.fetch(http, &url, range).await else { continue };
            let Ok(init) = Init::parse(&fetched.body) else { continue };
            for track in init.tracks.iter().filter(|t| &t.handler == b"vide") {
                let Some(entry) = track.entries.iter().flatten().find(|e| e.crypto.protected) else { continue };
                if reps.is_empty() {
                    *lock(&self.scheme) = if matches!(&entry.scheme, b"cbcs" | b"cbc1") { Scheme::Cbcs } else { Scheme::Cenc };
                }
                reps.push(Rep { track: format!("{url}#{}", track.id), base: url.clone(), kid: Some(entry.crypto.kid), init: Some((url.clone(), range)), single: None, whole: false, video: true });
            }
        }
        reps
    }

    /// Each variant as a video representation named by its address, its key taken from its `EXT-X-KEY`'s
    /// `KEYID`, else from its first init segment.
    async fn variant_reps(&self, session: &Session, http: &Http, medias: impl Iterator<Item = (&Url, &(String, Url))>) -> Vec<Rep> {
        let mut reps = Vec::new();
        for (variant, (text, url)) in medias {
            let init = hls::maps(text, url).into_iter().next();
            let kid = match (hls::key_id(text), &init) {
                (Some(kid), _) => {
                    lock(&self.kids).insert(variant.to_string(), Some(kid));
                    Some(kid)
                }
                (None, Some(init)) => self.learn(session, http, variant.as_str(), init).await,
                (None, None) => None,
            };
            reps.push(Rep { track: variant.to_string(), base: url.clone(), kid, init, single: None, whole: false, video: true });
        }
        reps
    }

    async fn init(&self, session: &Session, http: &Http, track: &str) -> Result<Arc<Init>> {
        if let Some(init) = lock(&self.inits).get(track).cloned() {
            return Ok(init);
        }
        let source = lock(&self.sources).get(track).cloned();
        let Some((url, range)) = source else { return Err(drm_error(DrmError::Malformed(format!("no init segment for {track}")))) };
        let fetched = session.fetch(http, &url, range).await?;
        let init = Arc::new(Init::parse(&fetched.body).map_err(drm_error)?);
        lock(&self.inits).insert(track.to_string(), init.clone());
        Ok(init)
    }

    async fn index(&self, session: &Session, http: &Http, rep: &Rep) -> Result<Index> {
        if let Some(index) = lock(&self.indexes).get(&rep.track).cloned() {
            return Ok(index);
        }
        let Some(((start, end), _)) = rep.single else { return Err(drm_error(DrmError::Malformed("no index".into()))) };
        let fetched = session.fetch(http, &rep.base, Some((start, end))).await?;
        let index = Index::parse(&fetched.body, start).map_err(drm_error)?;
        lock(&self.indexes).insert(rep.track.clone(), index.clone());
        Ok(index)
    }

    /// Licences for the keys of `segment` that none so far brought, through its `pssh` boxes or its init's.
    pub(super) async fn license_new(&self, segment: &Segment, init: &Init) -> Result<()> {
        let known = self.cdm.keys();
        if segment.kids().iter().any(|kid| !known.iter().any(|k| &k.kid == kid)) {
            for pssh in segment.pssh.iter().chain(&init.pssh).filter(|p| p.is_widevine()) {
                self.license(pssh).await?;
            }
        }
        Ok(())
    }

    /// `body` made clear in place, whether it is an init or a media segment of `track`. Anything else is left.
    async fn clear(&self, session: &Session, http: &Http, track: &str, body: &mut [u8], origin: u64) -> Result<()> {
        let Ok(boxes) = mp4::children(body, 0..body.len()) else { return Ok(()) };
        let has_moof = boxes.iter().any(|b| &b.kind == b"moof");
        let init = if boxes.iter().any(|b| &b.kind == b"moov") {
            let init = Arc::new(cenc::clear_init_segment(body).map_err(drm_error)?);
            lock(&self.inits).insert(track.to_string(), init.clone());
            if !has_moof {
                return Ok(());
            }
            init
        } else if has_moof {
            self.init(session, http, track).await?
        } else {
            return Ok(());
        };
        let segment = Segment::parse(body, &init, origin).map_err(drm_error)?;
        self.license_new(&segment, &init).await?;
        if let Some(e) = segment.kids().iter().find_map(|k| lock(&self.decode_only).get(k).cloned()) {
            return Err(drm_error(e));
        }
        cenc::clear_segment(body, &segment, &*self.cdm).await.map_err(|e| self.error(e))
    }
}

/// A whole upstream answer, or the byte range of it that was asked.
pub(super) struct Fetched {
    pub url: Url,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    /// The size of the whole resource, when the server said.
    pub total: Option<u64>,
}

impl Session {
    /// `url` (a byte range of it) as a whole, through the provider's filter when the playback asks.
    pub(super) async fn fetch(&self, http: &Http, url: &Url, range: Option<(u64, u64)>) -> Result<Fetched> {
        let mut answer = self.open_upstream(http, url, range.map(|(start, end)| format!("bytes={start}-{end}"))).await?;
        if !(200..300).contains(&answer.status) {
            return Err(IptvError::Http(answer.status));
        }
        let partial = answer.status == 206;
        let total = answer.header("content-range").and_then(|v| v.rsplit('/').next()?.trim().parse().ok());
        let content_type = answer.header("content-type").map(str::to_string);
        let mut body = Vec::new();
        while let Some(chunk) = answer.chunk().await? {
            if body.len() + chunk.len() > Http::SEND_LIMIT {
                return Err(IptvError::Network(format!("{url}: larger than {} MB", Http::SEND_LIMIT >> 20)));
            }
            body.extend_from_slice(&chunk);
        }
        if let Some((start, end)) = range.filter(|_| !partial) {
            let end = (end as usize).min(body.len().saturating_sub(1));
            body = body.get(start as usize..=end).map(<[u8]>::to_vec).unwrap_or_default();
        }
        let mut media = Media { content_type, body };
        if self.relay.filter {
            media = self.provider.filter(&self.config, &answer.url, media).await?;
        }
        Ok(Fetched { url: answer.url, content_type: media.content_type, body: media.body, total })
    }

    /// The relay's address for `resource`: a base the player names segments under, or one resource.
    fn local_resource(&self, port: u16, token: &str, resource: &Resource, extension: &str) -> Url {
        let Some(protected) = &self.protected else { return self.local(port, token, &Url::parse("http://invalid/").expect("URL")) };
        let number = lock(&protected.resources).number(resource);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let name = match resource {
            Resource::Base { .. } => format!("p{number}/"),
            _ if extension.is_empty() => format!("p{number}"),
            _ => format!("p{number}.{extension}"),
        };
        Url::parse(&format!("http://{address}/{token}/{name}")).expect("relay address")
    }
}

/// The answer to `name` (with its `query`) in a protected session.
#[allow(clippy::too_many_arguments)]
pub(super) async fn answer(http: &Http, session: &Session, protected: &Protected, name: &str, query: Option<&str>, range: Option<String>, port: u16, token: &str) -> Response<Body> {
    let (head, rest) = name.split_once('/').map_or((name, None), |(head, rest)| (head, Some(rest)));
    let number = head.strip_prefix('p').and_then(|h| h.split('.').next()).and_then(|n| n.parse::<usize>().ok());
    let Some(resource) = number.and_then(|n| lock(&protected.resources).get(n)) else { return status(StatusCode::NOT_FOUND) };
    let answered = match resource {
        Resource::Manifest(url) => manifest(http, session, protected, &url, port, token).await,
        Resource::Plain(url) => session.relay_one(http, &Fetch { upstream: url, port, token, date: None }, range).await,
        Resource::Base { url, track } => {
            let rest = rest.unwrap_or_default();
            let relative = match query {
                Some(query) => format!("{rest}?{query}"),
                None => rest.to_string(),
            };
            match url.join(&relative) {
                Ok(upstream) => segment(http, session, protected, upstream, None, &track, range).await,
                Err(_) => Ok(status(StatusCode::NOT_FOUND)),
            }
        }
        Resource::Segment { url, range: own, track } => segment(http, session, protected, url, own, &track, range).await,
    };
    match answered {
        Ok(response) => response,
        Err(IptvError::Http(code)) => status(StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY)),
        Err(e) => {
            log::warn!("relay: protected stream: {e}");
            status(StatusCode::BAD_GATEWAY)
        }
    }
}

/// The key of an init segment's protected video track.
pub(super) fn video_kid(init: &Init) -> Option<[u8; 16]> {
    init.tracks.iter().filter(|t| &t.handler == b"vide").flat_map(|t| t.entries.iter().flatten()).find(|e| e.crypto.protected).map(|e| e.crypto.kid)
}

/// The track of an HLS init segment.
pub(super) fn track_key((url, range): &Source) -> String {
    match range {
        Some((start, end)) => format!("{url}#{start}-{end}"),
        None => url.to_string(),
    }
}

/// The extension players guess formats from, when it is plain.
fn extension(url: &Url) -> String {
    let name = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or_default();
    name.rsplit_once('.').map(|(_, ext)| ext).filter(|ext| (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or_default().to_string()
}

async fn manifest(http: &Http, session: &Session, protected: &Protected, url: &Url, port: u16, token: &str) -> Result<Response<Body>> {
    let fetched = session.fetch(http, url, None).await?;
    let text = String::from_utf8_lossy(&fetched.body);
    let protection = &protected.protection;
    if hls::is_playlist(&text) {
        let body = hls::rewrite(&text, &fetched.url, &mut |named| match named {
            Named::Playlist(url) => session.local_resource(port, token, &Resource::Manifest(url), "m3u8"),
            Named::Plain(url) => {
                let extension = extension(&url);
                session.local_resource(port, token, &Resource::Plain(url), &extension)
            }
            Named::Segment { url, range, track } => {
                let key = track_key(&track);
                lock(&protection.sources).insert(key.clone(), track);
                let extension = extension(&url);
                session.local_resource(port, token, &Resource::Segment { url, range, track: key }, &extension)
            }
        }, &|variant| protection.keep_variant(variant))
        .map_err(drm_error)?;
        return Ok(bytes_response(StatusCode::OK, body.into_bytes(), Some("application/vnd.apple.mpegurl"), None));
    }
    let Some(manifest) = Manifest::parse(&text, &fetched.url) else { return Err(IptvError::BadResponse(format!("{url}: neither DASH nor HLS"))) };
    protection.remember(&manifest.reps);
    let mut indexes = HashMap::new();
    for rep in manifest.reps.iter().filter(|r| r.single.is_some()) {
        indexes.insert(rep.track.clone(), protection.index(session, http, rep).await?);
    }
    let body = manifest.rewrite(
        |rep| protection.keep(rep),
        |rep| match (indexes.remove(&rep.track), rep.single) {
            (Some(index), Some(((index_start, _), init))) => {
                let segment = |range| Resource::Segment { url: rep.base.clone(), range: Some(range), track: rep.track.clone() };
                let init = session.local_resource(port, token, &segment(init.unwrap_or((0, index_start.saturating_sub(1)))), "mp4");
                let media = index.references.iter().map(|(r, _)| session.local_resource(port, token, &segment((r.start, r.end - 1)), "m4s")).collect();
                Addressing::List { index, init, media }
            }
            _ if rep.whole => {
                let extension = extension(&rep.base);
                Addressing::Base(session.local_resource(port, token, &Resource::Segment { url: rep.base.clone(), range: None, track: rep.track.clone() }, &extension))
            }
            _ => Addressing::Base(session.local_resource(port, token, &Resource::Base { url: rep.base.clone(), track: rep.track.clone() }, "")),
        },
    );
    Ok(bytes_response(StatusCode::OK, body.into_bytes(), Some("application/dash+xml"), None))
}

/// A segment of `track`, decrypted. `own` is its byte range upstream; a player's `range` with both ends, on a
/// segment without one, is taken for it (a segment list's `mediaRange`), any other is cut from the clear segment.
#[allow(clippy::too_many_arguments)]
async fn segment(http: &Http, session: &Session, protected: &Protected, url: Url, own: Option<(u64, u64)>, track: &str, range: Option<String>) -> Result<Response<Body>> {
    let asked = range.as_deref().and_then(parse_range);
    let (upstream, cut) = match (own, asked) {
        (Some(own), asked) => (Some(own), asked),
        (None, Some((start, Some(end)))) => (Some((start, end)), None),
        (None, asked) => (None, asked),
    };
    let mut fetched = session.fetch(http, &url, upstream).await?;
    protected.protection.clear(session, http, track, &mut fetched.body, upstream.map_or(0, |r| r.0)).await?;
    let content_type = fetched.content_type.as_deref();
    if let (None, Some((start, _))) = (own, upstream) {
        let end = start + (fetched.body.len() as u64).saturating_sub(1);
        let total = fetched.total.map_or("*".to_string(), |t| t.to_string());
        return Ok(bytes_response(StatusCode::PARTIAL_CONTENT, fetched.body, content_type, Some(format!("bytes {start}-{end}/{total}"))));
    }
    Ok(match cut {
        None | Some((0, None)) => bytes_response(StatusCode::OK, fetched.body, content_type, None),
        Some((start, end)) => cut_response(fetched.body, start, end, content_type),
    })
}

/// `bytes=a-b` or `bytes=a-`.
fn parse_range(header: &str) -> Option<(u64, Option<u64>)> {
    let (start, end) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    Some((start.trim().parse().ok()?, if end.trim().is_empty() { None } else { Some(end.trim().parse().ok()?) }))
}

fn cut_response(body: Vec<u8>, start: u64, end: Option<u64>, content_type: Option<&str>) -> Response<Body> {
    let total = body.len() as u64;
    let end = end.unwrap_or(u64::MAX).min(total.saturating_sub(1));
    if start > end || start >= total {
        return status(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let part = body[start as usize..=end as usize].to_vec();
    bytes_response(StatusCode::PARTIAL_CONTENT, part, content_type, Some(format!("bytes {start}-{end}/{total}")))
}

fn bytes_response(code: StatusCode, body: Vec<u8>, content_type: Option<&str>, content_range: Option<String>) -> Response<Body> {
    let mut response = Response::new(Full::new(Bytes::from(body)).map_err(|e| match e {}).boxed_unsync());
    *response.status_mut() = code;
    if let Some(value) = content_type.and_then(|ct| HeaderValue::from_str(ct).ok()) {
        response.headers_mut().insert(CONTENT_TYPE, value);
    }
    if let Some(value) = content_range.and_then(|cr| HeaderValue::from_str(&cr).ok()) {
        response.headers_mut().insert(CONTENT_RANGE, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use nightglass_drm::cenc::ClearKeys;
    use nightglass_drm::testing::*;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, Request as Asked, Respond, ResponseTemplate};

    use super::*;
    use crate::{Catalog, KeySystem, Manifest as Kind, ProviderInfo};

    const KID: [u8; 16] = [5; 16];
    const KEY: [u8; 16] = [0x42; 16];
    /// A Clear Key licence for `KID`, `KEY`.
    const LICENSE: &str = r#"{"keys":[{"kty":"oct","kid":"BQUFBQUFBQUFBQUFBQUFBQ","k":"QkJCQkJCQkJCQkJCQkJCQg"}]}"#;

    /// Answers licence requests as its licence server would, and remembers them.
    struct Licensed {
        info: ProviderInfo,
        answer: std::result::Result<String, IptvError>,
        asked: Mutex<Vec<LicenseRequest>>,
    }

    impl Provider for Licensed {
        fn info(&self) -> &ProviderInfo {
            &self.info
        }
        fn catalog<'a>(&'a self, _config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
            Box::pin(async { Ok(Catalog::default()) })
        }
        fn license<'a>(&'a self, _config: &'a Config, request: &'a LicenseRequest) -> BoxFuture<'a, Result<Vec<u8>>> {
            lock(&self.asked).push(request.clone());
            Box::pin(async move { self.answer.clone().map(String::into_bytes) })
        }
    }

    fn licensed(answer: std::result::Result<&str, IptvError>) -> Arc<Licensed> {
        let info = ProviderInfo { id: "l".into(), name: "L".into(), fields: Vec::new(), resolves_streams: true, presets: Vec::new() };
        Arc::new(Licensed { info, answer: answer.map(str::to_string), asked: Mutex::default() })
    }

    fn track() -> TrackSpec {
        TrackSpec { id: 1, audio: false, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) }
    }

    fn plain() -> Vec<SampleSpec> {
        vec![SampleSpec { data: (0..90).collect(), iv: vec![1; 8], subsamples: vec![(10, 80)] }, SampleSpec { data: vec![7; 33], iv: vec![2; 8], subsamples: vec![] }]
    }

    fn mdat(data: &[u8]) -> Vec<u8> {
        data[data.windows(4).position(|w| w == b"mdat").unwrap()..].to_vec()
    }

    fn playback(server: &MockServer, path: &str) -> Playback {
        let mut playback = Playback::from(Url::parse(&format!("{}{path}", server.uri())).unwrap());
        playback.drm = Some(crate::Drm { key_system: KeySystem::Widevine, manifest: Kind::Dash, certificate: None, pssh: None, context: "ctx".into() });
        playback
    }

    async fn get(url: &str, range: Option<&str>) -> (u16, Option<String>, Vec<u8>) {
        let mut request = reqwest::Client::new().get(url);
        if let Some(range) = range {
            request = request.header("Range", range);
        }
        let r = request.send().await.unwrap();
        let content_range = r.headers().get("content-range").map(|v| v.to_str().unwrap().to_string());
        (r.status().as_u16(), content_range, r.bytes().await.unwrap().to_vec())
    }

    fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
        let start = text.find(from).unwrap() + from.len();
        &text[start..start + text[start..].find(to).unwrap()]
    }

    #[tokio::test]
    async fn native_license_requests_keep_their_own_provider_and_context() {
        let relay = RelayServer::new(Http::new());
        let provider = licensed(Ok("license"));
        let refused = licensed(Err(IptvError::AuthFailed));
        let url = Url::parse("https://media.test/live.mpd").unwrap();
        let first = relay.license_url(provider.clone(), Config::new(), url.clone(), "private".into()).await.unwrap();
        let second = relay.license_url(refused.clone(), Config::new(), url.clone(), "second".into()).await.unwrap();
        assert_ne!(first, second);
        assert_eq!(first.host_str(), Some("127.0.0.1"));
        assert!(!first.as_str().contains("private"));
        assert!(relay.pool(first.as_str()).is_none());
        let client = reqwest::Client::new();
        assert_eq!(client.get(first.clone()).send().await.unwrap().status(), 405);
        assert_eq!(client.post(first.clone()).send().await.unwrap().status(), 400);
        assert_eq!(client.post(first.join("wrong").unwrap()).body("test").send().await.unwrap().status(), 404);
        assert_eq!(client.post(first.clone()).body(vec![0; (1 << 20) + 1]).send().await.unwrap().status(), 413);
        for challenge in [vec![0, 255], vec![1, 0, 9]] {
            let response = client.post(first.clone()).body(challenge.clone()).send().await.unwrap();
            assert_eq!(response.headers()["cache-control"], "no-store");
            assert_eq!(response.bytes().await.unwrap().as_ref(), b"license");
            let request = lock(&provider.asked).pop().unwrap();
            assert_eq!(request.challenge, challenge);
            assert_eq!(request.url, url);
            assert_eq!(request.context, "private");
        }
        let failure = client.post(second).body("test").send().await.unwrap();
        assert_eq!(failure.status(), 502);
        assert!(failure.bytes().await.unwrap().is_empty());
        assert_eq!(lock(&refused.asked)[0].context, "second");
        assert!(lock(&provider.asked).is_empty());
    }

    #[tokio::test]
    async fn a_dash_stream_plays_clear_through_the_relay() {
        let server = MockServer::start().await;
        let mpd = r#"<MPD type="static"><Period><AdaptationSet><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc" default_KID="05050505-0505-0505-0505-050505050505"/><SegmentTemplate initialization="$RepresentationID$/init.mp4" media="$RepresentationID$/$Number$.m4s" duration="2" timescale="1"/><Representation id="v" bandwidth="1"/></AdaptationSet></Period></MPD>"#;
        let init = init_segment(&[track()], &[Pssh::new(WIDEVINE, &[[0x12, 16].as_slice(), &KID].concat())]);
        let segment = media_segment(&track(), &encrypt(&track(), &KEY, &plain()), Aux::Senc, &[]);
        Mock::given(path("/s/manifest.mpd")).respond_with(ResponseTemplate::new(200).set_body_raw(mpd, "application/dash+xml")).mount(&server).await;
        Mock::given(path("/s/v/init.mp4")).respond_with(ResponseTemplate::new(200).set_body_raw(init.clone(), "video/mp4")).mount(&server).await;
        Mock::given(path("/s/v/1.m4s")).respond_with(ResponseTemplate::new(200).set_body_raw(segment.clone(), "video/mp4")).mount(&server).await;

        let provider = licensed(Ok(LICENSE));
        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(provider.clone(), Config::new(), playback(&server, "/s/manifest.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        assert_eq!((opened.url.host_str(), opened.drm.is_none()), (Some("127.0.0.1"), true));
        let asked = lock(&provider.asked).clone();
        assert_eq!(asked.len(), 1, "the licence is had before the player starts");
        assert_eq!((asked[0].kind, asked[0].context.as_str(), asked[0].url.path()), (LicenseKind::Request, "ctx", "/s/manifest.mpd"));
        assert!(String::from_utf8_lossy(&asked[0].challenge).contains("BQUFBQUFBQUFBQUFBQUFBQ"), "the pssh came from the init segment");

        let (status, _, body) = get(opened.url.as_str(), None).await;
        let manifest = String::from_utf8(body).unwrap();
        assert_eq!(status, 200);
        assert!(!manifest.contains("ContentProtection"), "{manifest}");
        let base = between(&manifest, "<BaseURL>", "</BaseURL>").to_string();
        assert!(base.starts_with("http://127.0.0.1:") && base.ends_with('/'), "{base}");

        let (status, _, clear_init) = get(&format!("{base}v/init.mp4"), Some("bytes=0-")).await;
        assert_eq!((status, clear_init.len()), (200, init.len()));
        assert!(find(&clear_init, b"avc1") && !find(&clear_init, b"encv") && !find(&clear_init, b"pssh"));
        let (status, _, clear) = get(&format!("{base}v/1.m4s"), None).await;
        assert_eq!(status, 200);
        assert_eq!(mdat(&clear), mdat(&media_segment(&track(), &plain(), Aux::Senc, &[])));
        assert!(!find(&clear, b"senc"));
        let (status, content_range, part) = get(&format!("{base}v/1.m4s"), Some("bytes=4-")).await;
        assert_eq!((status, content_range, part), (206, Some(format!("bytes 4-{}/{}", clear.len() - 1, clear.len())), clear[4..].to_vec()));
        assert_eq!(get(&format!("{base}v/9.m4s"), None).await.0, 404, "upstream 404 is passed on");
        assert_eq!(lock(&provider.asked).len(), 1);
    }

    /// Byte ranges of one file, as a server that honours `Range` answers them.
    struct Ranged(Vec<u8>);

    impl Respond for Ranged {
        fn respond(&self, request: &Asked) -> ResponseTemplate {
            let range = request.headers.get("range").and_then(|v| v.to_str().ok()).and_then(parse_range);
            match range {
                Some((start, end)) => {
                    let end = end.unwrap_or(self.0.len() as u64 - 1);
                    ResponseTemplate::new(206).insert_header("content-range", format!("bytes {start}-{end}/{}", self.0.len()).as_str()).set_body_raw(self.0[start as usize..=end as usize].to_vec(), "video/mp4")
                }
                None => ResponseTemplate::new(200).set_body_raw(self.0.clone(), "video/mp4"),
            }
        }
    }

    #[tokio::test]
    async fn a_single_file_representation_becomes_a_list_of_segments() {
        let server = MockServer::start().await;
        let init = init_segment(&[track()], &[]);
        let segment = media_segment(&track(), &encrypt(&track(), &KEY, &plain()), Aux::Senc, &[]);
        let mut sidx = vec![0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0x03, 0xe8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        sidx.extend_from_slice(&(segment.len() as u32).to_be_bytes());
        sidx.extend_from_slice(&[0, 0, 0x07, 0xd0, 0x90, 0, 0, 0]);
        let sidx = bx(b"sidx", &sidx);
        let file = [init.clone(), sidx.clone(), segment.clone()].concat();
        let (index_start, index_end) = (init.len(), init.len() + sidx.len() - 1);
        let mpd = format!(
            r#"<MPD><Period><AdaptationSet><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>{}</pssh></ContentProtection><Representation id="a"><BaseURL>a.mp4</BaseURL><SegmentBase indexRange="{index_start}-{index_end}"><Initialization range="0-{}"/></SegmentBase></Representation></AdaptationSet></Period></MPD>"#,
            "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=",
            init.len() - 1
        );
        Mock::given(path("/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        Mock::given(path("/a.mp4")).respond_with(Ranged(file)).mount(&server).await;

        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/m.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        let manifest = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        assert!(manifest.contains(r#"<S t="0" d="2000"/>"#) && !manifest.contains("SegmentBase"), "{manifest}");
        let init_url = between(&manifest, r#"<Initialization sourceURL=""#, "\"").to_string();
        let media_url = between(&manifest, r#"<SegmentURL media=""#, "\"").to_string();
        let clear_init = get(&init_url, None).await.2;
        assert_eq!(clear_init.len(), init.len());
        assert!(!find(&clear_init, b"encv"));
        let clear = get(&media_url, Some("bytes=0-")).await.2;
        assert_eq!(clear.len(), segment.len());
        assert_eq!(mdat(&clear), mdat(&media_segment(&track(), &plain(), Aux::Senc, &[])));
    }

    #[tokio::test]
    async fn a_segment_list_range_goes_upstream_and_comes_back_clear() {
        let server = MockServer::start().await;
        let init = init_segment(&[track()], &[Pssh::new(WIDEVINE, &[[0x12, 16].as_slice(), &KID].concat())]);
        let segment = media_segment(&track(), &encrypt(&track(), &KEY, &plain()), Aux::SaizSaio, &[]);
        let file = [init.clone(), segment.clone()].concat();
        let (start, end) = (init.len(), file.len() - 1);
        let mpd = format!(
            r#"<MPD><Period><AdaptationSet><Representation id="v"><BaseURL>v.mp4</BaseURL><SegmentList duration="2"><Initialization range="0-{}"/><SegmentURL mediaRange="{start}-{end}"/></SegmentList></Representation></AdaptationSet></Period></MPD>"#,
            init.len() - 1
        );
        Mock::given(path("/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        Mock::given(path("/v.mp4")).respond_with(Ranged(file.clone())).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/m.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        let manifest = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        let base = between(&manifest, "<BaseURL>", "</BaseURL>").to_string();
        let (status, content_range, clear) = get(&base, Some(&format!("bytes={start}-{end}"))).await;
        assert_eq!((status, content_range), (206, Some(format!("bytes {start}-{end}/{}", file.len()))));
        assert_eq!(mdat(&clear), mdat(&media_segment(&track(), &plain(), Aux::SaizSaio, &[])));
    }

    #[tokio::test]
    async fn a_whole_file_comes_back_clear() {
        let server = MockServer::start().await;
        let init = init_segment(&[track()], &[Pssh::new(WIDEVINE, &[[0x12, 16].as_slice(), &KID].concat())]);
        let segment = media_segment(&track(), &encrypt(&track(), &KEY, &plain()), Aux::SaizSaio, &[]);
        let mpd = r#"<MPD><Period><AdaptationSet><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=</pssh></ContentProtection><Representation id="v" mimeType="video/mp4"><BaseURL>v.mp4</BaseURL></Representation></AdaptationSet></Period></MPD>"#;
        Mock::given(path("/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        Mock::given(path("/v.mp4")).respond_with(Ranged([init, segment].concat())).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/m.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        let manifest = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        let (status, _, clear) = get(between(&manifest, "<BaseURL>", "</BaseURL>"), None).await;
        assert_eq!(status, 200);
        assert_eq!(mdat(&clear), mdat(&media_segment(&track(), &plain(), Aux::SaizSaio, &[])));
    }

    #[tokio::test]
    async fn licence_failures_reach_the_caller() {
        let server = MockServer::start().await;
        let mpd = r#"<MPD><Period><AdaptationSet><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=</pssh></ContentProtection><Representation id="v"/></AdaptationSet></Period></MPD>"#;
        Mock::given(path("/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        let refused = relay.open_protected(licensed(Err(IptvError::Http(403))), Config::new(), playback(&server, "/m.mpd"), Arc::new(ClearKeys::default())).await;
        assert_eq!(refused.unwrap_err(), IptvError::Http(403), "the plugin's own error");
        let other_key = r#"{"keys":[{"kty":"oct","kid":"BgYGBgYGBgYGBgYGBgYGBg","k":"QkJCQkJCQkJCQkJCQkJCQg"}]}"#;
        let opened = relay.open_protected(licensed(Ok(other_key)), Config::new(), playback(&server, "/m.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        let mpd = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        assert!(mpd.contains(r#"<Representation id="v">"#), "no default_KID: nothing to leave out");
        let unprotected = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), Playback::from(opened.url.clone()), Arc::new(ClearKeys::default())).await;
        assert!(matches!(unprotected, Err(IptvError::Drm(_))));
    }

    #[tokio::test]
    async fn an_hls_stream_plays_clear_through_the_relay() {
        let server = MockServer::start().await;
        let cbcs = TrackSpec { id: 1, audio: false, scheme: *b"cbcs", crypto: crypto(KID, 0, Some(vec![9; 16]), (1, 9)) };
        let plain: Vec<SampleSpec> = (0..2).map(|i| SampleSpec { data: vec![i + 1; 200], iv: vec![], subsamples: vec![(5, 160), (35, 0)] }).collect();
        let init = init_segment(std::slice::from_ref(&cbcs), &[]);
        let segment = media_segment(&cbcs, &encrypt(&cbcs, &KEY, &plain), Aux::Senc, &[]);
        let key = r#"METHOD=SAMPLE-AES,URI="data:text/plain;base64,AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=",KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed""#;
        let master = format!("#EXTM3U\n#EXT-X-SESSION-KEY:{key}\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv/media.m3u8\n");
        let media = format!("#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-KEY:{key}\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:2,\n1.m4s\n#EXT-X-ENDLIST\n");
        Mock::given(path("/h/master.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(master, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/h/v/media.m3u8")).respond_with(ResponseTemplate::new(200).set_body_raw(media, "application/vnd.apple.mpegurl")).mount(&server).await;
        Mock::given(path("/h/v/init.mp4")).respond_with(ResponseTemplate::new(200).set_body_raw(init.clone(), "video/mp4")).mount(&server).await;
        Mock::given(path("/h/v/1.m4s")).respond_with(ResponseTemplate::new(200).set_body_raw(segment, "video/mp4")).mount(&server).await;

        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/h/master.m3u8"), Arc::new(ClearKeys::default())).await.unwrap();
        assert!(opened.url.path().ends_with(".m3u8"));
        let master = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        assert!(!master.contains("KEY"), "{master}");
        let variant = master.lines().find(|l| l.starts_with("http")).unwrap().to_string();
        let media = String::from_utf8(get(&variant, None).await.2).unwrap();
        assert!(!media.contains("EXT-X-KEY"), "{media}");
        let init_url = between(&media, "#EXT-X-MAP:URI=\"", "\"").to_string();
        let segment_url = media.lines().find(|l| l.starts_with("http")).unwrap().to_string();
        assert!(!find(&get(&init_url, None).await.2, b"encv"));
        let clear = get(&segment_url, None).await.2;
        assert_eq!(mdat(&clear), mdat(&media_segment(&cbcs, &plain, Aux::Senc, &[])));
    }

    #[tokio::test]
    async fn sample_aes_transport_streams_are_refused_before_playing() {
        let server = MockServer::start().await;
        let media = "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://k\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n#EXTINF:2,\n1.ts\n";
        Mock::given(path("/ts.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string(media)).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        let refused = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/ts.m3u8"), Arc::new(ClearKeys::default())).await;
        assert_eq!(refused.unwrap_err(), IptvError::Drm(DrmError::Unsupported("HLS in MPEG-TS with SAMPLE-AES".into()).to_string()));
    }

    #[test]
    fn the_helper_is_found_beside_the_app() {
        let dir = std::env::temp_dir().join(format!("nightglass-helper-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let suffix = std::env::consts::EXE_SUFFIX;
        assert_eq!(helper_in(Some(&dir)), dir.join(format!("nightglass-cdm{suffix}")), "as Cargo builds it");
        std::fs::write(dir.join(format!("nightglass-widevine{suffix}")), b"").unwrap();
        assert_eq!(helper_in(Some(&dir)), dir.join(format!("nightglass-widevine{suffix}")), "as the bundle ships it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Clear Key, but refusing video-shaped samples for some keys, as Google's desktop CDM does.
    struct DecoderOnly(ClearKeys, Vec<[u8; 16]>);

    impl Cdm for DecoderOnly {
        fn decrypt(&self, samples: Vec<nightglass_drm::protocol::Sample>, data: Vec<u8>) -> BoxFuture<'_, std::result::Result<Vec<u8>, DrmError>> {
            self.0.decrypt(samples, data)
        }
        fn license(&self, pssh: Pssh, exchange: Exchange) -> BoxFuture<'_, std::result::Result<Vec<Key>, DrmError>> {
            self.0.license(pssh, exchange)
        }
        fn probe<'a>(&'a self, kid: &'a [u8], video: bool, scheme: Scheme) -> BoxFuture<'a, std::result::Result<(), DrmError>> {
            Box::pin(async move {
                match self.1.iter().any(|k| k == kid) && video {
                    true => Err(DrmError::DecoderOnly { kid: hex(kid) }),
                    false => self.0.probe(kid, video, scheme).await,
                }
            })
        }
        fn keys(&self) -> Vec<Key> {
            self.0.keys()
        }
    }

    #[tokio::test]
    async fn video_widevine_only_decodes_itself_is_refused_before_playing() {
        let server = MockServer::start().await;
        let pssh = "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=";
        let set = |kind: &str, kid: &str, id: &str| format!(r#"<AdaptationSet contentType="{kind}"><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" default_KID="{kid}"/><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>{pssh}</pssh></ContentProtection><SegmentTemplate media="$Number$.m4s" initialization="i.mp4" duration="2"/><Representation id="{id}"/></AdaptationSet>"#);
        let five = "05050505-0505-0505-0505-050505050505";
        let six = "06060606-0606-0606-0606-060606060606";
        let one_key = format!("<MPD><Period>{}{}</Period></MPD>", set("video", five, "v"), set("audio", five, "a"));
        let two_keys = format!("<MPD><Period>{}{}{}</Period></MPD>", set("video", five, "hd"), set("video", six, "sd"), set("audio", five, "a"));
        Mock::given(path("/one.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(one_key)).mount(&server).await;
        Mock::given(path("/two.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(two_keys)).mount(&server).await;
        let both = r#"{"keys":[{"kty":"oct","kid":"BQUFBQUFBQUFBQUFBQUFBQ","k":"QkJCQkJCQkJCQkJCQkJCQg"},{"kty":"oct","kid":"BgYGBgYGBgYGBgYGBgYGBg","k":"QkJCQkJCQkJCQkJCQkJCQg"}]}"#;
        let relay = RelayServer::new(Http::new());
        let refused = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/one.mpd"), Arc::new(DecoderOnly(ClearKeys::default(), vec![KID]))).await;
        assert_eq!(refused.unwrap_err(), IptvError::Drm(DrmError::DecoderOnly { kid: hex(&KID) }.to_string()));
        let opened = relay.open_protected(licensed(Ok(both)), Config::new(), playback(&server, "/two.mpd"), Arc::new(DecoderOnly(ClearKeys::default(), vec![KID]))).await.unwrap();
        let mpd = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        assert!(!mpd.contains(r#"id="hd""#) && mpd.contains(r#"id="sd""#) && mpd.contains(r#"id="a""#), "the video its key can't decrypt goes, the audio with the same key stays: {mpd}");
    }

    /// Clear Key, refusing video-shaped samples as Google's desktop CDM does, and "decoding" them instead: each picture
    /// is filled with the last byte of its sample decrypted.
    struct Decoding(ClearKeys);

    struct Pictures;

    impl nightglass_drm::decode::VideoDecoder for Pictures {
        fn decode(&mut self, sample: Option<nightglass_drm::protocol::Sample>, mut data: Vec<u8>, timestamp: i64) -> BoxFuture<'_, std::result::Result<Option<nightglass_drm::decode::Frame>, DrmError>> {
            Box::pin(async move {
                if data.is_empty() {
                    return Ok(None);
                }
                if let Some(sample) = &sample {
                    nightglass_drm::cenc::decrypt_sample(&KEY, sample, &mut data)?;
                }
                let (width, height) = (u32::from(VIDEO_SIZE.0), u32::from(VIDEO_SIZE.1));
                let format = nightglass_drm::decode::PixelFormat::I420;
                Ok(Some(nightglass_drm::decode::Frame { width, height, format, timestamp, data: vec![*data.last().unwrap(); format.size(width as usize, height as usize)] }))
            })
        }
        fn reset(&mut self) -> BoxFuture<'_, std::result::Result<(), DrmError>> {
            Box::pin(async { Ok(()) })
        }
    }

    impl Cdm for Decoding {
        fn decrypt(&self, samples: Vec<nightglass_drm::protocol::Sample>, data: Vec<u8>) -> BoxFuture<'_, std::result::Result<Vec<u8>, DrmError>> {
            self.0.decrypt(samples, data)
        }
        fn license(&self, pssh: Pssh, exchange: Exchange) -> BoxFuture<'_, std::result::Result<Vec<Key>, DrmError>> {
            self.0.license(pssh, exchange)
        }
        fn probe<'a>(&'a self, kid: &'a [u8], video: bool, scheme: Scheme) -> BoxFuture<'a, std::result::Result<(), DrmError>> {
            Box::pin(async move { if video { Err(DrmError::DecoderOnly { kid: hex(kid) }) } else { self.0.probe(kid, video, scheme).await } })
        }
        fn keys(&self) -> Vec<Key> {
            self.0.keys()
        }
        fn decodes(&self) -> bool {
            true
        }
        fn open_decoder(&self, _config: nightglass_drm::decode::VideoConfig) -> BoxFuture<'_, std::result::Result<Box<dyn nightglass_drm::decode::VideoDecoder>, DrmError>> {
            Box::pin(async { Ok(Box::new(Pictures) as Box<dyn nightglass_drm::decode::VideoDecoder>) })
        }
    }

    /// The clusters of a decoded stream, as (track, frame), read to its end.
    fn clusters(data: &[u8]) -> Vec<(u8, Vec<u8>)> {
        fn vint(data: &[u8], at: &mut usize, marker: bool) -> u64 {
            let length = data[*at].leading_zeros() as usize + 1;
            let mut value = u64::from(if marker { data[*at] } else { data[*at] & (0xff >> length) });
            for i in 1..length {
                value = (value << 8) | u64::from(data[*at + i]);
            }
            *at += length;
            value
        }
        let mut at = 0;
        let mut found = Vec::new();
        while at < data.len() {
            let id = vint(data, &mut at, true);
            if id == 0x18538067 {
                at += 8;
                continue;
            }
            let size = vint(data, &mut at, false) as usize;
            if id == 0x1F43B675 {
                let (mut inner, end) = (at, at + size);
                while inner < end {
                    let id = vint(data, &mut inner, true);
                    let size = vint(data, &mut inner, false) as usize;
                    if id == 0xA3 {
                        found.push((data[inner] & 0x7f, data[inner + 4..inner + size].to_vec()));
                    }
                    inner += size;
                }
            }
            at += size;
        }
        found
    }

    /// A decoded stream read to its end.
    async fn read_decoded(address: String) -> Vec<u8> {
        tokio::task::spawn_blocking(move || {
            let stream = decoded::open_stream(&address).unwrap();
            let (mut data, mut buf) = (Vec::new(), [0; 4096]);
            loop {
                match stream.read(&mut buf).unwrap() {
                    0 => return data,
                    n => data.extend_from_slice(&buf[..n]),
                }
            }
        })
        .await
        .unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn video_the_cdm_only_decodes_plays_decoded_with_its_sound() {
        let server = MockServer::start().await;
        let video = TrackSpec { id: 1, audio: false, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let audio = TrackSpec { id: 2, audio: true, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let picture = |last: u8| SampleSpec { data: [&[0, 0, 0, 21, 0x65][..], &[3; 19], &[last]].concat(), iv: vec![last; 8], subsamples: vec![(5, 20)] };
        let sound = |n: u8| SampleSpec { data: vec![n; 24], iv: vec![n; 8], subsamples: vec![] };
        let mount = |name: &'static str, body: Vec<u8>| Mock::given(path(name)).respond_with(ResponseTemplate::new(200).set_body_bytes(body)).mount(&server);
        mount("/d/vi.mp4", init_segment(std::slice::from_ref(&video), &[])).await;
        mount("/d/ai.mp4", init_segment(std::slice::from_ref(&audio), &[])).await;
        let decoded_at = |mut segment: Vec<u8>, time: u64| {
            let at = segment.windows(4).position(|w| w == b"tfdt").unwrap() + 8;
            segment[at..at + 8].copy_from_slice(&time.to_be_bytes());
            segment
        };
        for (n, name) in [(1u8, "/d/v1.m4s"), (2, "/d/v2.m4s")] {
            let segment = media_segment(&video, &encrypt(&video, &KEY, &[picture(10 * n), picture(10 * n + 1)]), Aux::Senc, &[]);
            mount(name, decoded_at(segment, 2 * u64::from(VIDEO_TIMESCALE) * u64::from(n - 1))).await;
        }
        for (n, name) in [(1u8, "/d/a1.m4s"), (2, "/d/a2.m4s")] {
            let segment = media_segment(&audio, &encrypt(&audio, &KEY, &[sound(n)]), Aux::Senc, &[]);
            mount(name, decoded_at(segment, 2 * u64::from(AUDIO_TIMESCALE) * u64::from(n - 1))).await;
        }
        let pssh = "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=";
        let set = |kind: &str, prefix: &str| format!(r#"<AdaptationSet contentType="{kind}" lang="fr"><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" default_KID="05050505-0505-0505-0505-050505050505"/><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>{pssh}</pssh></ContentProtection><SegmentTemplate timescale="1" media="{prefix}$Number$.m4s" initialization="{prefix}i.mp4"><SegmentTimeline><S d="2" r="1"/></SegmentTimeline></SegmentTemplate><Representation id="{prefix}" bandwidth="1" height="16"/></AdaptationSet>"#);
        let mpd = format!(r#"<MPD type="static" mediaPresentationDuration="PT4S"><Period>{}{}</Period></MPD>"#, set("video", "v"), set("audio", "a"));
        Mock::given(path("/d/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;

        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected_shown(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/d/m.mpd"), Arc::new(Decoding(ClearKeys::default())), Some(400)).await.unwrap();
        assert_eq!(opened.url.scheme(), "nightglass-cdm");
        let data = read_decoded(opened.url.to_string()).await;
        assert!(data.windows(14).any(|w| w == b"V_UNCOMPRESSED") && data.windows(5).any(|w| w == b"A_AAC"));
        let blocks = clusters(&data);
        assert_eq!(blocks.iter().map(|(t, f)| (*t, f[0])).collect::<Vec<_>>(), vec![(1, 10), (1, 11), (2, 1), (1, 20), (1, 21), (2, 2)], "in timestamp order");
        let pictures: Vec<u8> = blocks.iter().filter(|(t, _)| *t == 1).map(|(_, f)| f[0]).collect();
        assert_eq!(pictures, vec![10, 11, 20, 21], "every picture, decrypted through the decoder");
        let sounds: Vec<Vec<u8>> = blocks.iter().filter(|(t, _)| *t == 2).map(|(_, f)| f.clone()).collect();
        assert_eq!(sounds, vec![vec![1; 24], vec![2; 24]], "the sound decrypted");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn hls_whose_video_the_cdm_only_decodes_plays_decoded_with_its_rendition() {
        let server = MockServer::start().await;
        let video = TrackSpec { id: 1, audio: false, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let audio = TrackSpec { id: 2, audio: true, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let picture = |last: u8| SampleSpec { data: [&[0, 0, 0, 21, 0x65][..], &[3; 19], &[last]].concat(), iv: vec![last; 8], subsamples: vec![(5, 20)] };
        let sound = |n: u8| SampleSpec { data: vec![n; 24], iv: vec![n; 8], subsamples: vec![] };
        let mount = |name: &'static str, body: Vec<u8>| Mock::given(path(name)).respond_with(ResponseTemplate::new(200).set_body_bytes(body)).mount(&server);
        mount("/h/vi.mp4", init_segment(std::slice::from_ref(&video), &[])).await;
        mount("/h/ai.mp4", init_segment(std::slice::from_ref(&audio), &[])).await;
        let decoded_at = |mut segment: Vec<u8>, time: u64| {
            let at = segment.windows(4).position(|w| w == b"tfdt").unwrap() + 8;
            segment[at..at + 8].copy_from_slice(&time.to_be_bytes());
            segment
        };
        for (n, name) in [(1u8, "/h/v1.m4s"), (2, "/h/v2.m4s")] {
            let segment = media_segment(&video, &encrypt(&video, &KEY, &[picture(10 * n), picture(10 * n + 1)]), Aux::Senc, &[]);
            mount(name, decoded_at(segment, u64::from(VIDEO_TIMESCALE) * (10 + 2 * u64::from(n - 1)))).await;
        }
        for (n, name) in [(1u8, "/h/a1.m4s"), (2, "/h/a2.m4s")] {
            let segment = media_segment(&audio, &encrypt(&audio, &KEY, &[sound(n)]), Aux::Senc, &[]);
            mount(name, decoded_at(segment, u64::from(AUDIO_TIMESCALE) * (10 + 2 * u64::from(n - 1)))).await;
        }
        let pssh = "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=";
        let media = |prefix: &str| {
            format!(
                "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:2\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-KEY:METHOD=SAMPLE-AES-CTR,KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\",URI=\"data:text/plain;base64,{pssh}\"\n#EXT-X-MAP:URI=\"{prefix}i.mp4\"\n#EXTINF:2,\n{prefix}1.m4s\n#EXTINF:2,\n{prefix}2.m4s\n#EXT-X-ENDLIST\n"
            )
        };
        let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",LANGUAGE=\"fr\",NAME=\"VF\",DEFAULT=YES,URI=\"a.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=16x16,AUDIO=\"a\"\nv.m3u8\n";
        Mock::given(path("/h/master.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string(master)).mount(&server).await;
        Mock::given(path("/h/v.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string(media("v"))).mount(&server).await;
        Mock::given(path("/h/a.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string(media("a"))).mount(&server).await;

        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/h/master.m3u8"), Arc::new(Decoding(ClearKeys::default()))).await.unwrap();
        assert_eq!(opened.url.scheme(), "nightglass-cdm");
        let data = read_decoded(opened.url.to_string()).await;
        assert!(data.windows(6).any(|w| w == b"\x22\xB5\x9C\x82fr"), "the rendition's language");
        let blocks = clusters(&data);
        assert_eq!(blocks.iter().map(|(t, f)| (*t, f[0])).collect::<Vec<_>>(), vec![(1, 10), (1, 11), (2, 1), (1, 20), (1, 21), (2, 2)], "in timestamp order");
        let cluster = data.windows(4).position(|w| w == [0x1F, 0x43, 0xB6, 0x75]).unwrap() + 4;
        let timestamp = cluster + data[cluster].leading_zeros() as usize + 1;
        assert_eq!(data[timestamp..timestamp + 3], [0xE7, 0x81, 0x00], "timestamps from the first picture's, 10 s into its media time");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_decoded_vod_seeks_to_its_cues_and_back() {
        let server = MockServer::start().await;
        let video = TrackSpec { id: 1, audio: false, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let audio = TrackSpec { id: 2, audio: true, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let picture = |last: u8| SampleSpec { data: [&[0, 0, 0, 21, 0x65][..], &[3; 19], &[last]].concat(), iv: vec![last; 8], subsamples: vec![(5, 20)] };
        let sound = |n: u8| SampleSpec { data: vec![n; 24], iv: vec![n; 8], subsamples: vec![] };
        let mount = |name: String, body: Vec<u8>| Mock::given(path(name)).respond_with(ResponseTemplate::new(200).set_body_bytes(body)).mount(&server);
        mount("/s/vi.mp4".into(), init_segment(std::slice::from_ref(&video), &[])).await;
        mount("/s/ai.mp4".into(), init_segment(std::slice::from_ref(&audio), &[])).await;
        let decoded_at = |mut segment: Vec<u8>, time: u64| {
            let at = segment.windows(4).position(|w| w == b"tfdt").unwrap() + 8;
            segment[at..at + 8].copy_from_slice(&time.to_be_bytes());
            segment
        };
        for n in 1..=3u8 {
            let segment = media_segment(&video, &encrypt(&video, &KEY, &[picture(10 * n), picture(10 * n + 1)]), Aux::Senc, &[]);
            mount(format!("/s/v{n}.m4s"), decoded_at(segment, 2 * u64::from(VIDEO_TIMESCALE) * u64::from(n - 1))).await;
            let segment = media_segment(&audio, &encrypt(&audio, &KEY, &[sound(n)]), Aux::Senc, &[]);
            mount(format!("/s/a{n}.m4s"), decoded_at(segment, 2 * u64::from(AUDIO_TIMESCALE) * u64::from(n - 1))).await;
        }
        let pssh = "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=";
        let set = |kind: &str, prefix: &str| format!(r#"<AdaptationSet contentType="{kind}" lang="fr"><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" default_KID="05050505-0505-0505-0505-050505050505"/><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>{pssh}</pssh></ContentProtection><SegmentTemplate timescale="1" media="{prefix}$Number$.m4s" initialization="{prefix}i.mp4"><SegmentTimeline><S d="2" r="2"/></SegmentTimeline></SegmentTemplate><Representation id="{prefix}" bandwidth="1" height="16"/></AdaptationSet>"#);
        let mpd = format!(r#"<MPD type="static" mediaPresentationDuration="PT6S"><Period>{}{}</Period></MPD>"#, set("video", "v"), set("audio", "a"));
        Mock::given(path("/s/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;

        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/s/m.mpd"), Arc::new(Decoding(ClearKeys::default()))).await.unwrap();
        let address = opened.url.to_string();
        tokio::task::spawn_blocking(move || {
            let stream = decoded::open_stream(&address).unwrap();
            assert!(stream.seekable(), "a VOD");
            let mut buf = vec![0; 1 << 20];
            let n = stream.read(&mut buf).unwrap();
            let header = buf[..n].to_vec();
            assert!(header.windows(4).any(|w| w == [0x1C, 0x53, 0xBB, 0x6B]), "cues");
            assert!(header.windows(3).any(|w| w == [0x44, 0x89, 0x88]), "a duration");
            let length = header.len() as u64;
            let mut rest = |stream: &decoded::Stream| {
                let mut data = Vec::new();
                loop {
                    match stream.read(&mut buf).unwrap() {
                        0 => return clusters(&data).into_iter().map(|(t, f)| (t, f[0])).collect::<Vec<_>>(),
                        n => data.extend_from_slice(&buf[..n]),
                    }
                }
            };
            stream.seek(length + 2 * (1 << 40)).unwrap();
            assert_eq!(rest(&stream), vec![(1, 30), (1, 31), (2, 3)], "from the third segment on");
            stream.seek(length).unwrap();
            assert_eq!(rest(&stream), vec![(1, 10), (1, 11), (2, 1), (1, 20), (1, 21), (2, 2), (1, 30), (1, 31), (2, 3)], "from the first again");
            assert!(stream.seek(length + 5).is_err(), "no cue there");
            assert!(stream.seek(length + 3 * (1 << 40)).is_err(), "past the last cue");
            stream.seek(2).unwrap();
            let mut again = vec![0; header.len() - 2];
            let mut at = 0;
            while at < again.len() {
                at += stream.read(&mut again[at..]).unwrap();
            }
            assert_eq!(again, header[2..], "the header again, then the stream from its start");
            assert_eq!(rest(&stream).first(), Some(&(1, 10)));
        })
        .await
        .unwrap();
    }

    const SIX: [u8; 16] = [6; 16];
    const SEVEN: [u8; 16] = [7; 16];
    const PSSH: &str = "AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAUFBQUFBQUFBQUFBQUFBQU=";
    const FIVE_AND_SIX: &str = r#"{"keys":[{"kty":"oct","kid":"BQUFBQUFBQUFBQUFBQUFBQ","k":"QkJCQkJCQkJCQkJCQkJCQg"},{"kty":"oct","kid":"BgYGBgYGBgYGBgYGBgYGBg","k":"QkJCQkJCQkJCQkJCQkJCQg"}]}"#;

    fn uuid(kid: [u8; 16]) -> String {
        let h = hex(&kid);
        format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
    }

    /// A picture whose decoded frame is filled with `last`.
    fn picture(last: u8) -> SampleSpec {
        SampleSpec { data: [&[0, 0, 0, 21, 0x65][..], &[3; 19], &[last]].concat(), iv: vec![last; 8], subsamples: vec![(5, 20)] }
    }

    fn timed(mut segment: Vec<u8>, time: u64) -> Vec<u8> {
        let at = segment.windows(4).position(|w| w == b"tfdt").unwrap() + 8;
        segment[at..at + 8].copy_from_slice(&time.to_be_bytes());
        segment
    }

    /// Under `/{prefix}/`: for each `(name, kid, first)`, an init segment and two 2-second segments of two pictures,
    /// filled with `first` then `first + 1`, and `first + 10` then `first + 11`; a sound track under the name `a`,
    /// with key `KID`.
    async fn mount_tracks(server: &MockServer, prefix: &str, videos: &[(&str, [u8; 16], u8)]) {
        let audio = TrackSpec { id: 2, audio: true, scheme: *b"cenc", crypto: crypto(KID, 8, None, (0, 0)) };
        let mount = |name: String, body: Vec<u8>| Mock::given(path(name)).respond_with(ResponseTemplate::new(200).set_body_bytes(body)).mount(server);
        for &(name, kid, first) in videos {
            let video = TrackSpec { id: 1, audio: false, scheme: *b"cenc", crypto: crypto(kid, 8, None, (0, 0)) };
            mount(format!("/{prefix}/{name}/i.mp4"), init_segment(std::slice::from_ref(&video), &[])).await;
            for n in 1..=2u8 {
                let at = first + 10 * (n - 1);
                let segment = media_segment(&video, &encrypt(&video, &KEY, &[picture(at), picture(at + 1)]), Aux::Senc, &[]);
                mount(format!("/{prefix}/{name}/{n}.m4s"), timed(segment, 2 * u64::from(VIDEO_TIMESCALE) * u64::from(n - 1))).await;
            }
        }
        mount(format!("/{prefix}/a/i.mp4"), init_segment(std::slice::from_ref(&audio), &[])).await;
        for n in 1..=2u8 {
            let segment = media_segment(&audio, &encrypt(&audio, &KEY, &[SampleSpec { data: vec![n; 24], iv: vec![n; 8], subsamples: vec![] }]), Aux::Senc, &[]);
            mount(format!("/{prefix}/a/{n}.m4s"), timed(segment, 2 * u64::from(AUDIO_TIMESCALE) * u64::from(n - 1))).await;
        }
    }

    /// A VOD of the representations `(id, height, kid)` and a sound track, each named by the key of its own
    /// `ContentProtection`, or by its init segment's alone when `kid` is none.
    fn ladder(videos: &[(&str, u32, Option<[u8; 16]>)]) -> String {
        let named = |kid: Option<[u8; 16]>| kid.map(|k| format!(r#"<ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc" default_KID="{}"/>"#, uuid(k))).unwrap_or_default();
        let reps: String = videos.iter().map(|(id, height, kid)| format!(r#"<Representation id="{id}" bandwidth="{height}" height="{height}">{}</Representation>"#, named(*kid))).collect();
        let template = r#"<SegmentTemplate timescale="1" media="$RepresentationID$/$Number$.m4s" initialization="$RepresentationID$/i.mp4"><SegmentTimeline><S d="2" r="1"/></SegmentTimeline></SegmentTemplate>"#;
        let widevine = format!(r#"<ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><pssh>{PSSH}</pssh></ContentProtection>"#);
        format!(
            r#"<MPD type="static" mediaPresentationDuration="PT4S"><Period><AdaptationSet contentType="video">{widevine}{template}{reps}</AdaptationSet><AdaptationSet contentType="audio" lang="fr">{}{widevine}{template}<Representation id="a" bandwidth="1"/></AdaptationSet></Period></MPD>"#,
            named(Some(KID))
        )
    }

    /// The pictures of a decoded stream, each by the byte it is filled with.
    fn pictures(data: &[u8]) -> Vec<u8> {
        clusters(data).into_iter().filter(|(t, _)| *t == 1).map(|(_, f)| f[0]).collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_cdm_decodes_the_tallest_representation_its_licence_has_a_key_for() {
        let server = MockServer::start().await;
        mount_tracks(&server, "k", &[("v1080", SEVEN, 100), ("v720", SIX, 70), ("v540", KID, 40), ("v360", KID, 10)]).await;
        let mpd = ladder(&[("v1080", 1080, Some(SEVEN)), ("v720", 720, None), ("v540", 540, Some(KID)), ("v360", 360, Some(KID))]);
        Mock::given(path("/k/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        for shown in [None, Some(700), Some(400)] {
            let opened = relay.open_protected_shown(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/k/m.mpd"), Arc::new(Decoding(ClearKeys::default())), shown).await.unwrap();
            assert_eq!(pictures(&read_decoded(opened.url.to_string()).await), vec![40, 41, 50, 51], "540p for {shown:?}: the licence has no key for 1080p, nor for 720p, as its init segment names it");
        }
        let opened = relay.open_protected_shown(licensed(Ok(FIVE_AND_SIX)), Config::new(), playback(&server, "/k/m.mpd"), Arc::new(Decoding(ClearKeys::default())), None).await.unwrap();
        assert_eq!(pictures(&read_decoded(opened.url.to_string()).await), vec![70, 71, 80, 81], "720p once the licence has its key");
    }

    #[tokio::test]
    async fn decrypted_dash_offers_only_the_representations_its_licence_has_a_key_for() {
        let server = MockServer::start().await;
        mount_tracks(&server, "c", &[("v1080", SEVEN, 100), ("v720", SIX, 70), ("v540", KID, 40)]).await;
        let mpd = ladder(&[("v1080", 1080, Some(SEVEN)), ("v720", 720, None), ("v540", 540, Some(KID))]);
        Mock::given(path("/c/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/c/m.mpd"), Arc::new(ClearKeys::default())).await.unwrap();
        let mpd = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        assert!(!mpd.contains(r#"id="v1080""#) && !mpd.contains(r#"id="v720""#) && mpd.contains(r#"id="v540""#) && mpd.contains(r#"id="a""#), "{mpd}");
    }

    #[tokio::test]
    async fn a_licence_with_no_key_for_any_video_fails_at_once() {
        let server = MockServer::start().await;
        mount_tracks(&server, "n", &[("v1080", SEVEN, 100), ("v720", SIX, 70)]).await;
        let mpd = ladder(&[("v1080", 1080, Some(SEVEN)), ("v720", 720, None)]);
        Mock::given(path("/n/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(mpd)).mount(&server).await;
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=2,RESOLUTION=1920x1080\nv1080.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=1280x720\nv720.m3u8\n";
        Mock::given(path("/n/master.m3u8")).respond_with(ResponseTemplate::new(200).set_body_string(master)).mount(&server).await;
        for (name, kid) in [("v1080", Some(SEVEN)), ("v720", None)] {
            Mock::given(path(format!("/n/{name}.m3u8"))).respond_with(ResponseTemplate::new(200).set_body_string(variant(name, kid))).mount(&server).await;
        }
        let expected = IptvError::Drm("The licence gives no key for any video quality this player can use.".into());
        let relay = RelayServer::new(Http::new());
        for address in ["/n/m.mpd", "/n/master.m3u8"] {
            let cdms: [Arc<dyn Cdm>; 2] = [Arc::new(ClearKeys::default()), Arc::new(Decoding(ClearKeys::default()))];
            for cdm in cdms {
                let refused = tokio::time::timeout(Duration::from_secs(5), relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, address), cdm)).await.expect("no waiting");
                assert_eq!(refused.unwrap_err(), expected, "{address}");
            }
        }
    }

    /// A media playlist of `name`'s two segments, its key named by `KEYID` when `kid` is.
    fn variant(name: &str, kid: Option<[u8; 16]>) -> String {
        let keyid = kid.map(|k| format!(",KEYID=0x{}", hex(&k))).unwrap_or_default();
        format!(
            "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:2\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-KEY:METHOD=SAMPLE-AES-CTR,KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\",URI=\"data:text/plain;base64,{PSSH}\"{keyid}\n#EXT-X-MAP:URI=\"{name}/i.mp4\"\n#EXTINF:2,\n{name}/1.m4s\n#EXTINF:2,\n{name}/2.m4s\n#EXT-X-ENDLIST\n"
        )
    }

    /// A master playlist of the variants `(name, height, kid)` and their sound.
    async fn mount_hls(server: &MockServer, prefix: &str, variants: &[(&str, u32, Option<[u8; 16]>)]) {
        let mut master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",LANGUAGE=\"fr\",NAME=\"VF\",DEFAULT=YES,URI=\"a.m3u8\"\n".to_string();
        for &(name, height, kid) in variants {
            master.push_str(&format!("#EXT-X-STREAM-INF:BANDWIDTH={height},RESOLUTION={}x{height},AUDIO=\"a\"\n{name}.m3u8\n", height * 16 / 9));
            Mock::given(path(format!("/{prefix}/{name}.m3u8"))).respond_with(ResponseTemplate::new(200).set_body_string(variant(name, kid))).mount(server).await;
        }
        Mock::given(path(format!("/{prefix}/a.m3u8"))).respond_with(ResponseTemplate::new(200).set_body_string(variant("a", Some(KID)))).mount(server).await;
        Mock::given(path(format!("/{prefix}/master.m3u8"))).respond_with(ResponseTemplate::new(200).set_body_string(master)).mount(server).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn hls_decodes_and_offers_only_the_variants_its_licence_has_a_key_for() {
        let server = MockServer::start().await;
        mount_tracks(&server, "h", &[("v1080", SEVEN, 100), ("v720", SIX, 70), ("v540", KID, 40)]).await;
        mount_hls(&server, "h", &[("v1080", 1080, Some(SEVEN)), ("v720", 720, None), ("v540", 540, Some(KID))]).await;
        let relay = RelayServer::new(Http::new());
        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/h/master.m3u8"), Arc::new(Decoding(ClearKeys::default()))).await.unwrap();
        assert_eq!(pictures(&read_decoded(opened.url.to_string()).await), vec![40, 41, 50, 51], "540p: no key for 1080p, by its KEYID, nor for 720p, by its init segment");

        let opened = relay.open_protected(licensed(Ok(LICENSE)), Config::new(), playback(&server, "/h/master.m3u8"), Arc::new(ClearKeys::default())).await.unwrap();
        let master = String::from_utf8(get(opened.url.as_str(), None).await.2).unwrap();
        let offered: Vec<&str> = master.lines().filter(|l| l.starts_with("#EXT-X-STREAM-INF")).collect();
        assert_eq!(offered, vec!["#EXT-X-STREAM-INF:BANDWIDTH=540,RESOLUTION=960x540,AUDIO=\"a\""], "{master}");
        assert_eq!(master.lines().filter(|l| l.starts_with("http")).count(), 1, "{master}");
    }

    /// Clear Key, decoding through a decoder that stops taking `SIX` after `left` of its pictures, as one does when a
    /// licence renewal drops a key. Pictures of `SIX` are twice as large as the others.
    struct Fading(ClearKeys, Arc<Mutex<usize>>);

    struct FadingPictures(Arc<Mutex<usize>>);

    impl nightglass_drm::decode::VideoDecoder for FadingPictures {
        fn decode(&mut self, sample: Option<nightglass_drm::protocol::Sample>, data: Vec<u8>, timestamp: i64) -> BoxFuture<'_, std::result::Result<Option<nightglass_drm::decode::Frame>, DrmError>> {
            Box::pin(async move {
                let six = sample.as_ref().is_some_and(|s| s.kid == SIX);
                if six {
                    let mut left = lock(&self.0);
                    *left = left.checked_sub(1).ok_or_else(|| DrmError::NoKey { kid: hex(&SIX) })?;
                }
                let frame = Pictures.decode(sample, data, timestamp).await?;
                Ok(frame.map(|mut f| {
                    if six {
                        (f.width, f.height) = (f.width * 2, f.height * 2);
                        f.data = vec![f.data[0]; f.format.size(f.width as usize, f.height as usize)];
                    }
                    f
                }))
            })
        }
        fn reset(&mut self) -> BoxFuture<'_, std::result::Result<(), DrmError>> {
            Box::pin(async { Ok(()) })
        }
    }

    impl Cdm for Fading {
        fn decrypt(&self, samples: Vec<nightglass_drm::protocol::Sample>, data: Vec<u8>) -> BoxFuture<'_, std::result::Result<Vec<u8>, DrmError>> {
            self.0.decrypt(samples, data)
        }
        fn license(&self, pssh: Pssh, exchange: Exchange) -> BoxFuture<'_, std::result::Result<Vec<Key>, DrmError>> {
            self.0.license(pssh, exchange)
        }
        fn probe<'a>(&'a self, kid: &'a [u8], video: bool, scheme: Scheme) -> BoxFuture<'a, std::result::Result<(), DrmError>> {
            Box::pin(async move { if video { Err(DrmError::DecoderOnly { kid: hex(kid) }) } else { self.0.probe(kid, video, scheme).await } })
        }
        fn keys(&self) -> Vec<Key> {
            self.0.keys()
        }
        fn decodes(&self) -> bool {
            true
        }
        fn open_decoder(&self, _config: nightglass_drm::decode::VideoConfig) -> BoxFuture<'_, std::result::Result<Box<dyn nightglass_drm::decode::VideoDecoder>, DrmError>> {
            let left = self.1.clone();
            Box::pin(async move { Ok(Box::new(FadingPictures(left)) as Box<dyn nightglass_drm::decode::VideoDecoder>) })
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_key_the_decoder_stops_taking_falls_back_to_the_next_lower_representation() {
        let server = MockServer::start().await;
        mount_tracks(&server, "f", &[("v720", SIX, 70), ("v540", KID, 40)]).await;
        Mock::given(path("/f/m.mpd")).respond_with(ResponseTemplate::new(200).set_body_string(ladder(&[("v720", 720, Some(SIX)), ("v540", 540, Some(KID))]))).mount(&server).await;
        mount_hls(&server, "f", &[("v720", 720, Some(SIX)), ("v540", 540, Some(KID))]).await;
        let relay = RelayServer::new(Http::new());
        for address in ["/f/m.mpd", "/f/master.m3u8"] {
            let cdm = Arc::new(Fading(ClearKeys::default(), Arc::new(Mutex::new(2))));
            let opened = relay.open_protected(licensed(Ok(FIVE_AND_SIX)), Config::new(), playback(&server, address), cdm).await.unwrap();
            let address = opened.url.to_string();
            let first = read_decoded(address.clone()).await;
            assert_eq!(clusters(&first).iter().map(|(t, f)| (*t, f[0])).collect::<Vec<_>>(), vec![(1, 70), (1, 71), (2, 1)], "720p until its key goes");
            assert!(decoded::continues(&address), "the stream goes on at the same address");
            let then = read_decoded(address.clone()).await;
            assert_eq!(clusters(&then).iter().map(|(t, f)| (*t, f[0])).collect::<Vec<_>>(), vec![(1, 50), (1, 51), (2, 2)], "540p from the segment its key failed in, in a stream of its own");
            let sizes: Vec<usize> = [&first, &then].iter().map(|d| clusters(d).iter().find(|(t, _)| *t == 1).unwrap().1.len()).collect();
            assert_eq!(sizes[0], 4 * sizes[1], "a picture four times as large before");
            assert!(!decoded::continues(&address));
        }
    }
}
