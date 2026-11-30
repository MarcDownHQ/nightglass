//! The helper's loop: requests from stdin, the CDM's timers, and every answer and event to stdout. The CDM is only
//! ever called from this thread.

use std::collections::HashMap;
use std::io::{BufReader, Stdout, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nightglass_drm::protocol::{self, Codec, Envelope, Failure, FailureKind, Key, Message, MessageKind, Picture, Reply, Request, Sample, Scheme};
use nightglass_drm::mp4::Colour;
use nightglass_drm::shm::Shared;

use crate::ffi::{ColorSpace, Pattern, Size, SubsampleEntry, codec, profile, scheme, status};
use crate::host::{Callbacks, Deferred, Encrypted, Host, Instance, KeyStatus, Module};

pub fn run(module: Module) -> ExitCode {
    let events = Arc::new(Events { out: Mutex::new(std::io::stdout()), state: Mutex::default() });
    let host = Box::leak(Host::new(Box::new(Relay(events.clone()))));
    let instance = match module.create(host) {
        Ok(instance) => instance,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    events.send(&Message::Ready { protocol: protocol::PROTOCOL, cdm_version: module.version().to_string() }, &[]);

    let (requests, incoming) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = BufReader::new(std::io::stdin().lock());
        while let Ok(Some(frame)) = protocol::read_frame::<Envelope>(&mut stdin) {
            if requests.send(frame).is_err() {
                return;
            }
        }
    });

    let mut promises = 0u32;
    let mut memory: Option<Shared> = None;
    loop {
        events.run_due(&instance);
        let wait = events.next_timer().map_or(Duration::from_secs(3600), |at| at.saturating_duration_since(Instant::now()));
        let (envelope, payload) = match incoming.recv_timeout(wait) {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return ExitCode::SUCCESS,
        };
        events.run_due(&instance);
        let id = envelope.id;
        let mut promise = || {
            promises = promises.wrapping_add(1).max(1);
            lock(&events.state).promises.insert(promises, id);
            promises
        };
        match envelope.request {
            Request::Initialize { distinctive_identifier, persistent_state } => {
                lock(&events.state).initialize = Some(id);
                instance.initialize(distinctive_identifier, persistent_state);
            }
            Request::SetServerCertificate => instance.set_server_certificate(promise(), &payload),
            Request::CreateSession => instance.create_session(promise(), &payload),
            Request::UpdateSession { session } => instance.update_session(promise(), &session, &payload),
            Request::CloseSession { session } => instance.close_session(promise(), &session),
            Request::Decrypt { samples } => match decrypt(&instance, &events, &samples, &payload) {
                Ok(clear) => events.send(&Message::Reply { id, reply: Reply::Decrypted }, &clear),
                Err(failure) => events.send(&Message::Failed { id, failure }, &[]),
            },
            Request::OpenDecoder { codec, profile, width, height, scheme, colour, memory: name, size } => {
                if memory.take().is_some() {
                    instance.deinitialize_video_decoder();
                }
                match Shared::open(&name, size as usize) {
                    Ok(shared) => {
                        memory = Some(shared);
                        lock(&events.state).decoder = Some((id, codec));
                        let (cdm_codec, cdm_profile) = cdm_codec(codec, profile);
                        let size = Size { width: width as i32, height: height as i32 };
                        let code = instance.initialize_video_decoder(cdm_codec, cdm_profile, color_space(colour), size, &payload, cdm_scheme(scheme));
                        if code != status::DEFERRED_INITIALIZATION {
                            Relay(events.clone()).decoder_ready(code);
                        }
                    }
                    Err(e) => events.send(&Message::Failed { id, failure: malformed(format!("shared memory {name}: {e}")) }, &[]),
                }
            }
            Request::Decode { sample, timestamp } => {
                let answer = match memory.as_ref() {
                    Some(memory) => decode(&instance, memory, sample.as_ref(), &payload, timestamp),
                    None => Err(malformed("no decoder open".into())),
                };
                match answer {
                    Ok(picture) => events.send(&Message::Reply { id, reply: Reply::Picture { picture } }, &[]),
                    Err(failure) => events.send(&Message::Failed { id, failure }, &[]),
                }
            }
            Request::ResetDecoder => {
                instance.reset_video_decoder();
                events.send(&Message::Reply { id, reply: Reply::Done }, &[]);
            }
            Request::CloseDecoder => {
                if memory.take().is_some() {
                    instance.deinitialize_video_decoder();
                }
                events.send(&Message::Reply { id, reply: Reply::Done }, &[]);
            }
        }
        events.run_due(&instance);
    }
}

struct Events {
    out: Mutex<Stdout>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    timers: Vec<(Instant, usize)>,
    promises: HashMap<u32, u64>,
    initialize: Option<u64>,
    /// An `OpenDecoder` waiting for the CDM to say whether its decoder is ready.
    decoder: Option<(u64, Codec)>,
    deferred: Vec<Deferred>,
    /// Answers to promises, sent once the CDM call that settled them has returned: the CDM may report a session's
    /// keys after resolving its update, and the protocol puts events before the answer they belong to.
    answers: Vec<Message>,
}

impl Events {
    fn send(&self, message: &Message, payload: &[u8]) {
        let mut out = lock(&self.out);
        if protocol::write_frame(&mut *out, message, payload).and_then(|_| out.flush()).is_err() {
            std::process::exit(0);
        }
    }

    fn reply(&self, promise: u32, reply: Reply) {
        let mut state = lock(&self.state);
        if let Some(id) = state.promises.remove(&promise) {
            state.answers.push(Message::Reply { id, reply });
        }
    }

    fn answer_later(&self, message: Message) {
        lock(&self.state).answers.push(message);
    }

    fn next_timer(&self) -> Option<Instant> {
        lock(&self.state).timers.iter().map(|(at, _)| *at).min()
    }

    /// Timers that are due and answers the CDM asked for, until none is left: each may ask for more.
    fn run_due(&self, instance: &Instance) {
        loop {
            let now = Instant::now();
            let (due, deferred) = {
                let mut state = lock(&self.state);
                let (due, later): (Vec<_>, Vec<_>) = state.timers.drain(..).partition(|(at, _)| *at <= now);
                state.timers = later;
                (due, std::mem::take(&mut state.deferred))
            };
            if due.is_empty() && deferred.is_empty() {
                let answers = std::mem::take(&mut lock(&self.state).answers);
                for answer in &answers {
                    self.send(answer, &[]);
                }
                return;
            }
            for call in deferred {
                instance.answer(call);
            }
            for (_, context) in due {
                instance.timer_expired(context);
            }
        }
    }
}

struct Relay(Arc<Events>);

impl Callbacks for Relay {
    fn set_timer(&self, delay_ms: i64, context: usize) {
        let at = Instant::now() + Duration::from_millis(delay_ms.max(0) as u64);
        lock(&self.0.state).timers.push((at, context));
    }

    fn initialized(&self, success: bool) {
        let Some(id) = lock(&self.0.state).initialize.take() else { return };
        if success {
            self.0.answer_later(Message::Reply { id, reply: Reply::Initialized });
        } else {
            let failure = Failure { kind: FailureKind::Initialization, message: "the CDM did not initialise".into(), system_code: None, sample: None, kid: None };
            self.0.answer_later(Message::Failed { id, failure });
        }
    }

    fn new_session(&self, promise: u32, session: String) {
        self.0.reply(promise, Reply::Session { session });
    }

    fn resolved(&self, promise: u32) {
        self.0.reply(promise, Reply::Done);
    }

    fn rejected(&self, promise: u32, exception: u32, system_code: u32, message: String) {
        let Some(id) = lock(&self.0.state).promises.remove(&promise) else { return };
        let exception = match exception {
            0 => "TypeError",
            1 => "NotSupportedError",
            2 => "InvalidStateError",
            3 => "QuotaExceededError",
            _ => "error",
        };
        let message = if message.is_empty() { exception.to_string() } else { format!("{exception}: {message}") };
        let failure = Failure { kind: FailureKind::Rejected, message, system_code: Some(system_code), sample: None, kid: None };
        self.0.answer_later(Message::Failed { id, failure });
    }

    fn message(&self, session: String, kind: u32, message: Vec<u8>) {
        self.0.send(&Message::SessionMessage { session, kind: MessageKind::from_cdm(kind) }, &message);
    }

    fn keys(&self, session: String, keys: Vec<KeyStatus>) {
        let keys = keys.into_iter().map(|k| Key { kid: k.kid, status: k.status, system_code: k.system_code }).collect();
        self.0.send(&Message::Keys { session, keys }, &[]);
    }

    fn expiration(&self, session: String, time: f64) {
        self.0.send(&Message::Expiration { session, time }, &[]);
    }

    fn closed(&self, session: String) {
        self.0.send(&Message::Closed { session }, &[]);
    }

    fn deferred(&self, call: Deferred) {
        lock(&self.0.state).deferred.push(call);
    }

    fn decoder_ready(&self, code: u32) {
        let Some((id, codec)) = lock(&self.0.state).decoder.take() else { return };
        if code == status::SUCCESS {
            self.0.answer_later(Message::Reply { id, reply: Reply::Done });
        } else {
            let failure = Failure { kind: FailureKind::Initialization, message: format!("the CDM has no {codec:?} decoder for this stream (status {code})"), system_code: Some(code), sample: None, kid: None };
            self.0.answer_later(Message::Failed { id, failure });
        }
    }
}

fn malformed(message: String) -> Failure {
    Failure { kind: FailureKind::Malformed, message, system_code: None, sample: None, kid: None }
}

fn cdm_scheme(scheme: Option<Scheme>) -> u32 {
    match scheme {
        None => scheme::UNENCRYPTED,
        Some(Scheme::Cenc) => scheme::CENC,
        Some(Scheme::Cbcs) => scheme::CBCS,
    }
}

fn color_space(colour: Colour) -> ColorSpace {
    let range_id = match colour.full_range {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    ColorSpace { primary_id: colour.primaries, transfer_id: colour.transfer, matrix_id: colour.matrix, range_id }
}

/// The CDM's codec and profile for a configuration record's own profile.
fn cdm_codec(codec: Codec, record_profile: u8) -> (u32, u32) {
    match codec {
        Codec::H264 => (
            codec::H264,
            match record_profile {
                66 => profile::H264_BASELINE,
                77 => profile::H264_MAIN,
                88 => profile::H264_EXTENDED,
                110 => profile::H264_HIGH10,
                122 => profile::H264_HIGH422,
                244 => profile::H264_HIGH444,
                _ => profile::H264_HIGH,
            },
        ),
        Codec::Vp9 => (codec::VP9, profile::VP9_0 + u32::from(record_profile.min(3))),
        Codec::Av1 => (codec::AV1, profile::AV1_MAIN + u32::from(record_profile.min(2))),
    }
}

/// One sample through the decoder, its picture packed at the start of `memory`.
fn decode(instance: &Instance, memory: &Shared, sample: Option<&Sample>, data: &[u8], timestamp: i64) -> Result<Option<Picture>, Failure> {
    let decoded = match (sample, data.is_empty()) {
        (_, true) => instance.decode(None, timestamp),
        (None, false) => {
            let input = Encrypted { data, scheme: scheme::UNENCRYPTED, kid: &[], iv: &[], subsamples: &[], pattern: Pattern::default() };
            instance.decode(Some(&input), timestamp)
        }
        (Some(sample), false) => {
            let Some(subsamples) = for_decoder(&sample.subsamples, data.len()) else {
                return Err(malformed("subsamples larger than their sample".into()));
            };
            let (crypt, skip) = sample.pattern.unwrap_or((0, 0));
            let input = Encrypted {
                data,
                scheme: cdm_scheme(Some(sample.scheme)),
                kid: &sample.kid,
                iv: &sample.iv,
                subsamples: &subsamples,
                pattern: Pattern { crypt_byte_block: crypt.into(), skip_byte_block: skip.into() },
            };
            instance.decode(Some(&input), timestamp)
        }
    };
    match decoded {
        Ok(None) => Ok(None),
        Ok(Some(picture)) => {
            let (size, format) = picture.pack(unsafe { memory.bytes_mut() }).map_err(malformed)?;
            Ok(Some(Picture { width: picture.width, height: picture.height, format, timestamp: picture.timestamp, size: size as u32 }))
        }
        Err(code) => {
            let kind = if code == status::NO_KEY { FailureKind::NoKey } else { FailureKind::Decode };
            Err(Failure { kind, message: format!("DecryptAndDecodeFrame answered status {code}"), system_code: Some(code), sample: None, kid: sample.map(|s| s.kid.clone()) })
        }
    }
}

/// The subsamples of a whole sample as the decoder takes them: an entry with no protected bytes joins the next
/// entry's clear bytes, and whatever follows the last protected run is one more clear entry, so that they add up to
/// the sample.
fn for_decoder(subsamples: &[(u32, u32)], size: usize) -> Option<Vec<SubsampleEntry>> {
    if subsamples.is_empty() {
        return Some(Vec::new());
    }
    let (mut entries, mut clear, mut total) = (Vec::new(), 0u64, 0u64);
    for &(clear_bytes, cipher_bytes) in subsamples {
        total += u64::from(clear_bytes) + u64::from(cipher_bytes);
        clear += u64::from(clear_bytes);
        if cipher_bytes > 0 {
            entries.push(SubsampleEntry { clear_bytes: u32::try_from(clear).ok()?, cipher_bytes });
            clear = 0;
        }
    }
    clear += (size as u64).checked_sub(total)?;
    if clear > 0 {
        entries.push(SubsampleEntry { clear_bytes: u32::try_from(clear).ok()?, cipher_bytes: 0 });
    }
    Some(entries)
}

fn decrypt(instance: &Instance, events: &Events, samples: &[Sample], payload: &[u8]) -> Result<Vec<u8>, Failure> {
    let malformed = |message: String| Failure { kind: FailureKind::Malformed, message, system_code: None, sample: None, kid: None };
    let total: u64 = samples.iter().map(|s| u64::from(s.size)).sum();
    if total != payload.len() as u64 {
        return Err(malformed(format!("{} bytes for samples of {total}", payload.len())));
    }
    let mut out = Vec::with_capacity(payload.len());
    let mut offset = 0;
    for (index, sample) in samples.iter().enumerate() {
        let data = &payload[offset..offset + sample.size as usize];
        offset += sample.size as usize;
        let Some((subsamples, protected)) = for_cdm(&sample.subsamples, data.len()) else {
            return Err(Failure { sample: Some(index), ..malformed("subsamples larger than their sample".into()) });
        };
        if protected == 0 {
            out.extend_from_slice(data);
            continue;
        }
        events.run_due(instance);
        let (crypt, skip) = sample.pattern.unwrap_or((0, 0));
        let input = Encrypted {
            data: &data[..protected],
            scheme: match sample.scheme {
                Scheme::Cenc => scheme::CENC,
                Scheme::Cbcs => scheme::CBCS,
            },
            kid: &sample.kid,
            iv: &sample.iv,
            subsamples: &subsamples,
            pattern: Pattern { crypt_byte_block: crypt.into(), skip_byte_block: skip.into() },
        };
        match instance.decrypt(&input) {
            Ok(clear) if clear.len() == protected => {
                out.extend_from_slice(&clear);
                out.extend_from_slice(&data[protected..]);
            }
            Ok(clear) => return Err(Failure { sample: Some(index), ..malformed(format!("the CDM gave back {} bytes for {protected}", clear.len())) }),
            Err(code) => {
                let kind = if code == status::NO_KEY { FailureKind::NoKey } else { FailureKind::DecryptError };
                return Err(Failure { kind, message: format!("Decrypt answered status {code}"), system_code: Some(code), sample: Some(index), kid: Some(sample.kid.clone()) });
            }
        }
    }
    Ok(out)
}

/// The subsamples as Widevine takes them, and how many leading bytes they cover. It answers `kNoKey` to an entry
/// with no protected bytes: those join the next entry's clear bytes, and a clear run at the end stays out.
fn for_cdm(subsamples: &[(u32, u32)], size: usize) -> Option<(Vec<SubsampleEntry>, usize)> {
    if subsamples.is_empty() {
        return Some((Vec::new(), size));
    }
    let (mut entries, mut clear, mut total, mut covered) = (Vec::new(), 0u64, 0u64, 0u64);
    for &(clear_bytes, cipher_bytes) in subsamples {
        total += u64::from(clear_bytes) + u64::from(cipher_bytes);
        clear += u64::from(clear_bytes);
        if cipher_bytes > 0 {
            entries.push(SubsampleEntry { clear_bytes: u32::try_from(clear).ok()?, cipher_bytes });
            clear = 0;
            covered = total;
        }
    }
    (total <= size as u64).then_some((entries, covered as usize))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(pairs: &[(u32, u32)]) -> Vec<SubsampleEntry> {
        pairs.iter().map(|&(clear_bytes, cipher_bytes)| SubsampleEntry { clear_bytes, cipher_bytes }).collect()
    }

    #[test]
    fn subsamples_without_protected_bytes_join_the_next() {
        assert_eq!(for_cdm(&[], 40), Some((Vec::new(), 40)), "a whole-sample encryption");
        assert_eq!(for_cdm(&[(5, 16), (7, 0), (3, 16), (9, 0)], 56), Some((entries(&[(5, 16), (10, 16)]), 47)));
        assert_eq!(for_cdm(&[(10, 0), (6, 0)], 16), Some((Vec::new(), 0)), "nothing protected");
        assert_eq!(for_cdm(&[(10, 32)], 40), None, "larger than the sample");
    }

    #[test]
    fn decoder_subsamples_cover_the_whole_sample() {
        assert_eq!(for_decoder(&[], 40), Some(Vec::new()), "a whole-sample encryption");
        assert_eq!(for_decoder(&[(5, 16), (7, 0), (3, 16), (9, 0)], 60), Some(entries(&[(5, 16), (10, 16), (13, 0)])));
        assert_eq!(for_decoder(&[(5, 16), (3, 16)], 40), Some(entries(&[(5, 16), (3, 16)])), "several protected runs stay apart");
        assert_eq!(for_decoder(&[(10, 32)], 40), None, "larger than the sample");
    }

    #[test]
    fn record_profiles_name_the_cdm_s() {
        assert_eq!(cdm_codec(Codec::H264, 100), (codec::H264, profile::H264_HIGH));
        assert_eq!(cdm_codec(Codec::H264, 66), (codec::H264, profile::H264_BASELINE));
        assert_eq!(cdm_codec(Codec::Vp9, 2), (codec::VP9, profile::VP9_0 + 2));
        assert_eq!(cdm_codec(Codec::Av1, 0), (codec::AV1, profile::AV1_MAIN));
    }
}
