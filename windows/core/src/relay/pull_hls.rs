//! HLS playlists (RFC 8216) walked the way `pull` walks DASH: the variant and the audio renditions a decoded stream
//! follows, and the fMP4 segments each media playlist has on offer, laid out as one `Mpd` whose periods change with
//! `EXT-X-MAP`.

use std::collections::HashMap;

use nightglass_drm::DrmError;
use url::Url;

use super::dash::Source;
use super::hls::{attribute, byte_range, map};
use super::pull::{Clock, Kind, Mpd, Period, Rep, Seg, Set, date_time};

const SECOND: i64 = 1_000_000;

/// Media time in microseconds: HLS has no timeline of its own, a sample's time is its track's.
pub(super) const MEDIA_CLOCK: Clock = Clock { origin: 0, offset: 0, timescale: 1 };

/// A media playlist a decoded stream follows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Followed {
    pub url: Url,
    pub kind: Kind,
    pub height: u32,
    pub bandwidth: u64,
    pub lang: Option<String>,
    pub name: Option<String>,
    pub default: bool,
}

/// Of the variants `keep` takes, the one no taller than `cap` (the richest such), and the audio renditions of its
/// group that have playlists of their own; the variant again when its sound is muxed in. A media playlist stands for
/// itself.
pub(super) fn follow(text: &str, url: &Url, cap: u32, keep: &dyn Fn(&Url) -> bool) -> Vec<Followed> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if !lines.iter().any(|l| l.starts_with("#EXT-X-STREAM-INF:")) {
        let video = Followed { url: url.clone(), kind: Kind::Video, height: 0, bandwidth: 0, lang: None, name: None, default: true };
        return vec![video.clone(), Followed { kind: Kind::Audio, ..video }];
    }
    let mut variants = Vec::new();
    let mut renditions = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("#EXT-X-STREAM-INF:") {
            let Some(next) = lines[i + 1..].iter().find(|l| !l.is_empty() && !l.starts_with('#')) else { continue };
            let Ok(address) = url.join(next) else { continue };
            if !keep(&address) {
                continue;
            }
            let height = attribute(line, "RESOLUTION").and_then(|r| r.split_once(['x', 'X']).and_then(|(_, h)| h.parse().ok())).unwrap_or(0);
            let bandwidth = attribute(line, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0);
            let group = attribute(line, "AUDIO");
            variants.push((Followed { url: address, kind: Kind::Video, height, bandwidth, lang: None, name: None, default: true }, group));
        } else if line.starts_with("#EXT-X-MEDIA:") && attribute(line, "TYPE").is_some_and(|t| t.eq_ignore_ascii_case("AUDIO")) {
            let address = attribute(line, "URI").and_then(|u| url.join(&u).ok());
            let yes = |name: &str| attribute(line, name).is_some_and(|v| v.eq_ignore_ascii_case("YES"));
            renditions.push((attribute(line, "GROUP-ID"), address, attribute(line, "LANGUAGE"), attribute(line, "NAME"), yes("DEFAULT")));
        }
    }
    let fits = variants.iter().filter(|(v, _)| v.height <= cap).max_by_key(|(v, _)| (v.height, v.bandwidth));
    let Some((video, group)) = fits.or_else(|| variants.iter().min_by_key(|(v, _)| (v.height, v.bandwidth))).cloned() else { return Vec::new() };
    let mut followed = vec![video.clone()];
    let audio: Vec<_> = renditions.into_iter().filter(|r| group.is_some() && r.0 == group).collect();
    let mut seen = Vec::new();
    for (_, address, lang, name, default) in &audio {
        let Some(address) = address else { continue };
        if seen.contains(address) {
            continue;
        }
        seen.push(address.clone());
        followed.push(Followed { url: address.clone(), kind: Kind::Audio, height: 0, bandwidth: 0, lang: lang.clone(), name: name.clone(), default: *default });
    }
    if audio.is_empty() || audio.iter().all(|r| r.1.is_none()) {
        followed.push(Followed { kind: Kind::Audio, ..video });
    }
    followed
}

/// The segments of one media playlist, each with its init segment and its media sequence number.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Playlist {
    pub live: bool,
    /// `EXT-X-TARGETDURATION`, in microseconds.
    pub target: i64,
    pub segments: Vec<(u64, Seg, Source)>,
}

/// Where a previous fetch put a segment: its start and its discontinuity sequence number.
pub(super) type Known = HashMap<u64, (i64, u64)>;

/// `text`, fetched from `url`, at `now` (microseconds since the epoch). `known` holds what a previous fetch of the
/// same playlist said of its segments, by media sequence number, so that a live playlist keeps one timeline and one
/// numbering of its discontinuities.
pub(super) fn playlist(text: &str, url: &Url, now: i64, known: &Known) -> Result<Playlist, DrmError> {
    let Listing { live, target, segments: found, whole_key_at } = listing(text, url);
    let untyped = found.iter().position(|l| l.init.is_none());
    if let Some(at) = whole_key_at
        && untyped.is_none_or(|u| at <= u)
    {
        return Err(DrmError::Unsupported("HLS segments encrypted whole (AES-128) under Widevine".into()));
    }
    if untyped.is_some() {
        return Err(DrmError::Unsupported("HLS in MPEG-TS through Widevine's decoder".into()));
    }
    let starts = timeline(&found, live, now, known);
    let renumbered = found.iter().find_map(|l| known.get(&l.number).map(|&(_, era)| era.wrapping_sub(l.era))).unwrap_or(0);
    let segments = found
        .into_iter()
        .zip(starts)
        .filter(|(listed, _)| !listed.gap)
        .filter_map(|(l, start)| Some((l.number, Seg { start, duration: l.length, url: l.url, range: l.range, clock: MEDIA_CLOCK, discontinuity: Some(l.era.wrapping_add(renumbered)) }, l.init?)))
        .collect();
    Ok(Playlist { live, target, segments })
}

/// A media playlist as it lists its segments.
pub(super) struct Listing {
    pub live: bool,
    /// `EXT-X-TARGETDURATION`, in microseconds.
    pub target: i64,
    pub segments: Vec<Listed>,
    /// How many segments come before the first `EXT-X-KEY` with `METHOD=AES-128`.
    pub whole_key_at: Option<usize>,
}

pub(super) fn listing(text: &str, url: &Url) -> Listing {
    let mut live = true;
    let (mut target, mut sequence, mut era) = (0, 0u64, 0u64);
    let (mut init, mut duration, mut date, mut range, mut gap) = (None::<Source>, None::<i64>, None::<i64>, None, false);
    let mut next_offset = 0;
    let mut whole_key_at = None;
    let mut found: Vec<Listed> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(value) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            target = value.trim().parse::<i64>().unwrap_or(0).saturating_mul(SECOND);
        } else if let Some(value) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            sequence = value.trim().parse().unwrap_or(0);
        } else if let Some(value) = line.strip_prefix("#EXT-X-DISCONTINUITY-SEQUENCE:") {
            era = value.trim().parse().unwrap_or(0);
        } else if line == "#EXT-X-DISCONTINUITY" {
            era = era.saturating_add(1);
        } else if line == "#EXT-X-ENDLIST" || line.strip_prefix("#EXT-X-PLAYLIST-TYPE:").is_some_and(|t| t.trim().eq_ignore_ascii_case("VOD")) {
            live = false;
        } else if line.starts_with("#EXT-X-MAP:") {
            init = map(line, url);
        } else if line.starts_with("#EXT-X-KEY:") {
            if attribute(line, "METHOD").is_some_and(|m| m.eq_ignore_ascii_case("AES-128")) {
                whole_key_at.get_or_insert(found.len());
            }
        } else if let Some(value) = line.strip_prefix("#EXTINF:") {
            duration = value.split(',').next().and_then(|d| d.trim().parse::<f64>().ok()).map(|d| (d * SECOND as f64).round() as i64);
        } else if let Some(value) = line.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
            date = date_time(value);
        } else if let Some(value) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            range = byte_range(value, next_offset);
        } else if line == "#EXT-X-GAP" {
            gap = true;
        } else if !line.starts_with('#') {
            let Ok(address) = url.join(line) else { continue };
            if let Some((_, end)) = range {
                next_offset = end.saturating_add(1);
            }
            let length = duration.take().unwrap_or(target);
            found.push(Listed { number: sequence, era, date: date.take(), length, url: address, range: range.take(), init: init.clone(), gap: std::mem::take(&mut gap) });
            sequence = sequence.saturating_add(1);
        }
    }
    Listing { live, target, segments: found, whole_key_at }
}

/// A segment as its playlist lists it.
pub(super) struct Listed {
    pub number: u64,
    pub era: u64,
    pub date: Option<i64>,
    pub length: i64,
    pub url: Url,
    pub range: Option<(u64, u64)>,
    pub init: Option<Source>,
    pub gap: bool,
}

/// Each segment's time on the broadcaster's clock (microseconds since the epoch), from the first that carries an
/// `EXT-X-PROGRAM-DATE-TIME`.
pub(super) fn dates(listing: &Listing) -> Vec<(&Url, i64)> {
    let Some(first) = listing.segments.iter().position(|l| l.date.is_some()) else { return Vec::new() };
    let dated = &listing.segments[first..];
    dated.iter().map(|l| &l.url).zip(timeline(dated, listing.live, 0, &Known::new())).collect()
}

/// When each segment starts: from its `EXT-X-PROGRAM-DATE-TIME` or the one before it; else as a previous fetch had
/// it; else, live, so that the last ends now; else from 0.
fn timeline(found: &[Listed], live: bool, now: i64, known: &Known) -> Vec<i64> {
    let sum = |listed: &[Listed]| listed.iter().fold(0i64, |sum, l| sum.saturating_add(l.length));
    let anchor = found.iter().enumerate().find_map(|(i, l)| known.get(&l.number).map(|&(start, _)| start.saturating_sub(sum(&found[..i]))));
    let mut at = anchor.unwrap_or(if live { now.saturating_sub(sum(found)) } else { 0 });
    let mut starts = Vec::with_capacity(found.len());
    for listed in found {
        if let Some(date) = listed.date {
            at = date;
        }
        starts.push(at);
        at = at.saturating_add(listed.length);
    }
    starts
}

/// How far apart two tracks may place one discontinuity sequence and still be taken as running on one clock, in
/// microseconds.
pub(super) const AGREEING: i64 = 100_000;

/// Where one track puts each discontinuity sequence of an HLS stream on its playlist's timeline: a sequence's samples
/// keep the times they have among themselves, shifted as a whole.
#[derive(Debug, Default)]
pub(super) struct Eras {
    shifts: HashMap<u64, i64>,
    ends: HashMap<u64, i64>,
}

impl Eras {
    /// What to add to the media times of a segment of sequence `era` listed at `start`, whose samples show from
    /// `first` to `end` (microseconds): the shift the sequence has already, else the one that puts the segment at its
    /// start, never before where the sequence before it ended. `common` holds the shift the first track to reach each
    /// sequence chose; a shift within `AGREEING` of it is taken as it, so that tracks on one clock keep it.
    pub fn shift(&mut self, common: &mut HashMap<u64, i64>, era: u64, start: i64, (first, end): (i64, i64)) -> i64 {
        let shift = match self.shifts.get(&era) {
            Some(&shift) => shift,
            None => {
                let floor = era.checked_sub(1).and_then(|before| self.ends.get(&before)).map(|&ended| ended.saturating_sub(first));
                let own = start.saturating_sub(first).max(floor.unwrap_or(i64::MIN));
                let shift = match common.get(&era) {
                    Some(&shared) if shared.abs_diff(own) <= AGREEING as u64 && floor.is_none_or(|f| shared >= f) => shared,
                    Some(_) => own,
                    None => *common.entry(era).or_insert(own),
                };
                self.shifts.insert(era, shift);
                shift
            }
        };
        let ended = self.ends.entry(era).or_insert(i64::MIN);
        *ended = (*ended).max(end.saturating_add(shift));
        shift
    }
}

/// The media playlists a decoded stream follows as one manifest: a period for each run of segments under one
/// `EXT-X-MAP`, each playlist a set of one representation named by its address.
pub(super) fn manifest(followed: &[(Followed, Playlist)]) -> Mpd {
    let live = followed.iter().any(|(_, p)| p.live);
    let refresh = followed.iter().map(|(_, p)| p.target).filter(|t| *t > 0).min().map(|t| t / 2);
    let mut periods: Vec<Period> = Vec::new();
    for (index, (track, list)) in followed.iter().enumerate() {
        let mut runs: Vec<(Source, Vec<Seg>)> = Vec::new();
        for (_, seg, init) in &list.segments {
            match runs.last_mut() {
                Some((last, segs)) if last == init => segs.push(seg.clone()),
                _ => runs.push((init.clone(), vec![seg.clone()])),
            }
        }
        for (i, (init, segments)) in runs.into_iter().enumerate() {
            let rep = Rep { id: format!("{index}:{}", track.url), bandwidth: track.bandwidth, height: track.height, kid: None, init: Some(init), segments };
            let set = Set { kind: track.kind, lang: track.lang.clone(), label: track.name.clone(), main: track.default, reps: vec![rep] };
            match periods.get_mut(i) {
                Some(period) => period.sets.push(set),
                None => periods.push(Period { id: i.to_string(), sets: vec![set] }),
            }
        }
    }
    Mpd { dynamic: live, refresh, periods }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: &str = r#"#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="fr",NAME="Français",DEFAULT=YES,URI="audio/fr.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="en",NAME="English",URI="audio/en.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="other",LANGUAGE="de",URI="audio/de.m3u8"
#EXT-X-STREAM-INF:BANDWIDTH=6000000,RESOLUTION=1920x1080,AUDIO="aac"
v1080.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=3000000,RESOLUTION=1280x720,AUDIO="aac"
v720.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720,AUDIO="aac"
v720low.m3u8
#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=100000,URI="iframes.m3u8"
"#;

    fn base() -> Url {
        Url::parse("https://cdn.test/live/master.m3u8").unwrap()
    }

    #[test]
    fn the_variant_fits_the_cap_and_its_group_brings_the_sound() {
        let followed = follow(MASTER, &base(), 720, &|_| true);
        let names: Vec<(Kind, &str, Option<&str>, bool)> = followed.iter().map(|f| (f.kind, f.url.path(), f.lang.as_deref(), f.default)).collect();
        assert_eq!(names, vec![(Kind::Video, "/live/v720.m3u8", None, true), (Kind::Audio, "/live/audio/fr.m3u8", Some("fr"), true), (Kind::Audio, "/live/audio/en.m3u8", Some("en"), false)]);
        assert_eq!(follow(MASTER, &base(), 1080, &|_| true)[0].url.path(), "/live/v1080.m3u8");
        assert_eq!(follow(MASTER, &base(), 300, &|_| true)[0].url.path(), "/live/v720low.m3u8", "the smallest when none fits");
        let muxed = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=640x360\nv.m3u8\n";
        let followed = follow(muxed, &base(), 1080, &|_| true);
        assert_eq!(followed.iter().map(|f| (f.kind, f.url.path())).collect::<Vec<_>>(), vec![(Kind::Video, "/live/v.m3u8"), (Kind::Audio, "/live/v.m3u8")], "sound muxed in");
        let media = "#EXTM3U\n#EXTINF:2,\ns.mp4\n";
        assert_eq!(follow(media, &base(), 1080, &|_| true).len(), 2, "a media playlist stands for itself");
    }

    #[test]
    fn only_the_variants_kept_are_chosen_from() {
        let keep = |url: &Url| !url.path().ends_with("v720.m3u8");
        assert_eq!(follow(MASTER, &base(), 720, &keep)[0].url.path(), "/live/v720low.m3u8");
        assert!(follow(MASTER, &base(), 1080, &|_| false).is_empty(), "none left");
    }

    const LIVE: &str = r#"#EXTM3U
#EXT-X-TARGETDURATION:4
#EXT-X-MEDIA-SEQUENCE:100
#EXT-X-KEY:METHOD=SAMPLE-AES,URI="data:text/plain;base64,AAAA",KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"
#EXT-X-MAP:URI="init.mp4"
#EXTINF:4.0,
s100.m4s
#EXTINF:4.0,
s101.m4s
#EXT-X-GAP
#EXTINF:4.0,
s102.m4s
#EXT-X-BYTERANGE:500@0
#EXTINF:3.5,
big.m4s
#EXT-X-BYTERANGE:400
#EXTINF:4,
big.m4s
"#;

    #[test]
    fn live_playlists_end_now_then_keep_their_timeline() {
        let url = base().join("v.m3u8").unwrap();
        let list = playlist(LIVE, &url, 100 * SECOND, &HashMap::new()).unwrap();
        assert!(list.live);
        assert_eq!(list.target, 4 * SECOND);
        let got: Vec<_> = list.segments.iter().map(|(n, s, _)| (*n, s.start, s.url.path(), s.range)).collect();
        assert_eq!(got, vec![(100, 80_500_000, "/live/s100.m4s", None), (101, 84_500_000, "/live/s101.m4s", None), (103, 92_500_000, "/live/big.m4s", Some((0, 499))), (104, 96_000_000, "/live/big.m4s", Some((500, 899)))], "a gap is left out, its time kept");
        assert_eq!(list.segments[0].2, (url.join("init.mp4").unwrap(), None));
        let known: Known = list.segments.iter().map(|(n, s, _)| (*n, (s.start, s.discontinuity.unwrap()))).collect();
        let slid = LIVE.replace("SEQUENCE:100", "SEQUENCE:101").replacen("#EXTINF:4.0,\ns100.m4s\n", "", 1) + "#EXTINF:4,\nnew.m4s\n";
        let later = playlist(&slid, &url, 107 * SECOND, &known).unwrap();
        assert_eq!(later.segments.iter().map(|(n, s, _)| (*n, s.start)).collect::<Vec<_>>(), vec![(101, 84_500_000), (103, 92_500_000), (104, 96_000_000), (105, 100_000_000)]);
    }

    #[test]
    fn vod_playlists_start_at_zero_or_at_their_dates() {
        let vod = "#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-TARGETDURATION:2\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:2,\na.m4s\n#EXT-X-MAP:URI=\"j.mp4\"\n#EXTINF:2,\nb.m4s\n#EXT-X-ENDLIST\n";
        let list = playlist(vod, &base(), 0, &HashMap::new()).unwrap();
        assert!(!list.live);
        assert_eq!(list.segments.iter().map(|(_, s, i)| (s.start, i.0.path())).collect::<Vec<_>>(), vec![(0, "/live/i.mp4"), (2 * SECOND, "/live/j.mp4")]);
        let dated = vod.replace("#EXTINF:2,\na.m4s", "#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:01:00Z\n#EXTINF:2,\na.m4s");
        assert_eq!(playlist(&dated, &base(), 0, &HashMap::new()).unwrap().segments[1].1.start, 62 * SECOND);
        let mpd = manifest(&[(Followed { url: base(), kind: Kind::Video, height: 720, bandwidth: 1, lang: None, name: None, default: true }, list)]);
        assert_eq!((mpd.dynamic, mpd.refresh, mpd.periods.len()), (false, Some(SECOND), 2), "a period for each EXT-X-MAP");
        assert_eq!(mpd.periods[1].sets[0].reps[0].init.as_ref().map(|(u, _)| u.path()), Some("/live/j.mp4"));
    }

    #[test]
    fn discontinuities_count_up_and_keep_their_numbers_across_reloads() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:10\n#EXT-X-DISCONTINUITY-SEQUENCE:7\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:6,\na.m4s\n#EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"ad.mp4\"\n#EXTINF:6,\nb.m4s\n#EXTINF:6,\nc.m4s\n#EXT-X-DISCONTINUITY\n#EXTINF:6,\nd.m4s\n";
        let list = playlist(text, &base(), 100 * SECOND, &HashMap::new()).unwrap();
        let eras = |list: &Playlist| list.segments.iter().map(|(n, s, _)| (*n, s.discontinuity)).collect::<Vec<_>>();
        assert_eq!(eras(&list), vec![(10, Some(7)), (11, Some(8)), (12, Some(8)), (13, Some(9))]);
        let known: Known = list.segments.iter().map(|(n, s, _)| (*n, (s.start, s.discontinuity.unwrap()))).collect();
        let slid = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:12\n#EXT-X-MAP:URI=\"ad.mp4\"\n#EXTINF:6,\nc.m4s\n#EXT-X-DISCONTINUITY\n#EXTINF:6,\nd.m4s\n#EXTINF:6,\ne.m4s\n";
        let later = playlist(slid, &base(), 106 * SECOND, &known).unwrap();
        assert_eq!(eras(&later), vec![(12, Some(8)), (13, Some(9)), (14, Some(9))], "no DISCONTINUITY-SEQUENCE: numbered as the last fetch had them");
        let tagged = slid.replace("SEQUENCE:12\n", "SEQUENCE:12\n#EXT-X-DISCONTINUITY-SEQUENCE:8\n");
        assert_eq!(eras(&playlist(&tagged, &base(), 106 * SECOND, &HashMap::new()).unwrap()), eras(&later), "or as the tag numbers them");
        assert_eq!(later.segments.iter().map(|(_, s, _)| s.start).collect::<Vec<_>>(), list.segments[2..].iter().map(|(_, s, _)| s.start).chain([list.segments[3].1.start + 6 * SECOND]).collect::<Vec<_>>());
    }

    #[test]
    fn tracks_on_one_clock_share_a_sequence_s_shift_and_others_keep_their_own() {
        let mut common = HashMap::new();
        let (mut video, mut audio, mut other) = (Eras::default(), Eras::default(), Eras::default());
        assert_eq!(video.shift(&mut common, 3, 50 * SECOND, (400 * SECOND, 406 * SECOND)), -350 * SECOND);
        assert_eq!(audio.shift(&mut common, 3, 50 * SECOND, (400 * SECOND - 20_000, 406 * SECOND)), -350 * SECOND, "20 ms apart: one clock");
        assert_eq!(other.shift(&mut common, 3, 50 * SECOND, (401_200_000, 407 * SECOND)), 50 * SECOND - 401_200_000, "1.2 s apart: its own");
        assert_eq!(video.shift(&mut common, 3, 56 * SECOND, (406 * SECOND, 412_100_000)), -350 * SECOND, "a sequence keeps its shift");
        assert_eq!(video.shift(&mut common, 4, 62 * SECOND, (0, 6 * SECOND)), 62_100_000, "never before the sequence before ended");
    }

    #[test]
    fn transport_streams_and_whole_segment_keys_are_refused_by_name() {
        let ts = "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2,\na.ts\n";
        assert_eq!(playlist(ts, &base(), 0, &HashMap::new()).unwrap_err(), DrmError::Unsupported("HLS in MPEG-TS through Widevine's decoder".into()));
        let aes = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:2,\na.m4s\n";
        assert!(matches!(playlist(aes, &base(), 0, &HashMap::new()), Err(DrmError::Unsupported(_))));
    }

    #[test]
    fn dates_run_on_from_the_first_program_date_time() {
        let dated = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXTINF:6,\na.ts\n#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:01:00Z\n#EXTINF:5.005,\nb.ts\n#EXTINF:6,\nc.ts\n";
        let listing = listing(dated, &base());
        let found: Vec<(&str, i64)> = dates(&listing).into_iter().map(|(url, date)| (url.path(), date)).collect();
        assert_eq!(found, [("/live/b.ts", 60 * SECOND), ("/live/c.ts", 65_005_000)]);
        assert!(dates(&super::listing("#EXTM3U\n#EXTINF:6,\na.ts\n", &base())).is_empty());
    }
}
