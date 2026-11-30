//! A DASH manifest (ISO/IEC 23009-1) walked the way a player walks it: the representations of each period, and the
//! segments each one has on offer now, addressed by `SegmentTemplate` (with or without `SegmentTimeline`).

use url::Url;

use super::dash::{ByteRange, Source};
use crate::xml::{self, Element};

const SECOND: i64 = 1_000_000;
/// How far back a live stream that names no time-shift buffer is offered.
const LIVE_DEPTH: i64 = 600 * SECOND;
/// Segments one representation may list.
const MAX_SEGMENTS: usize = 100_000;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mpd {
    pub dynamic: bool,
    /// `minimumUpdatePeriod`, in microseconds.
    pub refresh: Option<i64>,
    pub periods: Vec<Period>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Period {
    pub id: String,
    pub sets: Vec<Set>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Video,
    Audio,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Set {
    pub kind: Kind,
    pub lang: Option<String>,
    pub label: Option<String>,
    /// Its `Role` says `main`.
    pub main: bool,
    pub reps: Vec<Rep>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rep {
    pub id: String,
    pub bandwidth: u64,
    pub height: u32,
    pub kid: Option<[u8; 16]>,
    pub init: Option<Source>,
    /// Those available now, in order; none when the representation is not addressed by a template.
    pub segments: Vec<Seg>,
}

/// Where a segment is, and when.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Seg {
    /// Microseconds: since the epoch for a live stream, since its start otherwise.
    pub start: i64,
    pub duration: i64,
    pub url: Url,
    pub range: Option<ByteRange>,
    pub clock: Clock,
    /// HLS's discontinuity sequence number: segments of different ones are timed apart.
    pub discontinuity: Option<u64>,
}

/// What turns a sample's media time into the microseconds `Seg::start` counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clock {
    pub origin: i64,
    pub offset: u64,
    pub timescale: u64,
}

impl Clock {
    /// A time in the manifest's timescale.
    pub fn at(&self, media: i128) -> i64 {
        let micros = (media - i128::from(self.offset)) * i128::from(SECOND) / i128::from(self.timescale.max(1));
        self.origin.saturating_add(saturate(micros))
    }

    /// A sample's time, in its track's own timescale (`mdhd`), which may not be the manifest's.
    pub fn sample(&self, media: i128, timescale: u32) -> i64 {
        let micros = media * i128::from(SECOND) / i128::from(timescale.max(1)) - i128::from(self.offset) * i128::from(SECOND) / i128::from(self.timescale.max(1));
        self.origin.saturating_add(saturate(micros))
    }
}

fn saturate(value: i128) -> i64 {
    i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })
}

/// `PnYnMnDTnHnMnS`, in microseconds.
pub(super) fn duration(text: &str) -> Option<i64> {
    let text = text.trim().strip_prefix('P')?;
    let (mut total, mut number, mut time) = (0f64, String::new(), false);
    for c in text.chars() {
        match c {
            'T' => time = true,
            '0'..='9' | '.' => number.push(c),
            unit => {
                let value: f64 = std::mem::take(&mut number).parse().ok()?;
                total += value
                    * match (unit, time) {
                        ('Y', false) => 365.0 * 86_400.0,
                        ('M', false) => 30.0 * 86_400.0,
                        ('W', false) => 7.0 * 86_400.0,
                        ('D', false) => 86_400.0,
                        ('H', true) => 3600.0,
                        ('M', true) => 60.0,
                        ('S', true) => 1.0,
                        _ => return None,
                    };
            }
        }
    }
    number.is_empty().then_some((total * SECOND as f64).round() as i64)
}

/// `YYYY-MM-DDThh:mm:ss[.f][Z|±hh:mm]`, in microseconds since the epoch.
pub(super) fn date_time(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, mo, d) = (date.next()??, date.next()??, date.next()??);
    let (clock, offset) = match time.find(['Z', '+']).or_else(|| time.rfind('-')) {
        Some(at) => {
            let zone = &time[at..];
            let offset = match zone.strip_prefix('Z') {
                Some(_) => 0,
                None => {
                    let sign = if zone.starts_with('-') { -1 } else { 1 };
                    let (h, m) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
                    sign * (h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60)
                }
            };
            (&time[..at], offset)
        }
        None => (time, 0),
    };
    let mut parts = clock.split(':');
    let (h, mi) = (parts.next()?.parse::<i64>().ok()?, parts.next()?.parse::<i64>().ok()?);
    let seconds: f64 = parts.next().unwrap_or("0").parse().ok()?;
    let whole = crate::xmltv::days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 - offset;
    whole.checked_mul(SECOND)?.checked_add((seconds * SECOND as f64).round() as i64)
}

fn base_of(element: &Element, parent: &Url) -> Url {
    element.child("BaseURL").and_then(|b| parent.join(b.text().trim()).ok()).unwrap_or_else(|| parent.clone())
}

fn default_kid(element: &Element) -> Option<[u8; 16]> {
    element.elements().filter(|e| e.name() == "ContentProtection").find_map(|cp| cp.attr("default_KID")).and_then(|k| nightglass_drm::unhex(&k)).and_then(|k| k.try_into().ok())
}

fn kind_of(text: &str) -> Kind {
    match text.split('/').next().unwrap_or_default() {
        "video" => Kind::Video,
        "audio" => Kind::Audio,
        _ => Kind::Other,
    }
}

/// A template's identifiers filled in.
fn expand(template: &str, id: &str, bandwidth: u64, number: u64, time: u64) -> Option<String> {
    let mut out = String::new();
    let mut parts = template.split('$');
    out.push_str(parts.next()?);
    while let Some(name) = parts.next() {
        let (name, format) = name.split_once('%').unwrap_or((name, ""));
        let width: usize = format.strip_prefix('0').and_then(|f| f.strip_suffix('d')).and_then(|w| w.parse().ok()).unwrap_or(0).min(20);
        match name {
            "" => out.push('$'),
            "RepresentationID" => out.push_str(id),
            "Number" => out.push_str(&format!("{number:0width$}")),
            "Time" => out.push_str(&format!("{time:0width$}")),
            "Bandwidth" => out.push_str(&format!("{bandwidth:0width$}")),
            _ => return None,
        }
        out.push_str(parts.next()?);
    }
    Some(out)
}

/// A template's attributes, the nearest level first.
struct Template<'a>(Vec<&'a Element>);

impl Template<'_> {
    fn attr(&self, name: &str) -> Option<String> {
        self.0.iter().find_map(|e| e.attr(name))
    }

    fn number(&self, name: &str) -> Option<u64> {
        self.attr(name).and_then(|v| v.trim().parse().ok())
    }
}

/// What a period's segments are measured against.
struct Window {
    dynamic: bool,
    now: i64,
    /// Microseconds since the epoch (live) or the stream's start of the period's beginning, and its end if known.
    start: i64,
    end: Option<i64>,
    depth: Option<i64>,
}

impl Mpd {
    /// `text`, fetched from `url`, as it stands at `now` (microseconds since the epoch).
    pub fn parse(text: &str, url: &Url, now: i64) -> Option<Mpd> {
        let nodes = xml::parse(text.trim_start_matches('\u{feff}'))?;
        let root = nodes.iter().find_map(|n| match n {
            xml::Node::Element(e) if e.name() == "MPD" => Some(e),
            _ => None,
        })?;
        let dynamic = root.attr("type").as_deref() == Some("dynamic");
        let available = if dynamic { root.attr("availabilityStartTime").and_then(|t| date_time(&t)).unwrap_or(0) } else { 0 };
        let depth = root.attr("timeShiftBufferDepth").and_then(|d| duration(&d));
        let total = root.attr("mediaPresentationDuration").and_then(|d| duration(&d));
        let base0 = base_of(root, url);
        let elements: Vec<&Element> = root.elements().filter(|e| e.name() == "Period").collect();
        let mut periods = Vec::new();
        let mut previous_end = Some(0);
        for (i, period) in elements.iter().enumerate() {
            let start = period.attr("start").and_then(|s| duration(&s)).or(previous_end).unwrap_or(0);
            let next_start = elements.get(i + 1).and_then(|p| p.attr("start")).and_then(|s| duration(&s));
            let end = period.attr("duration").and_then(|d| duration(&d)).map(|d| start.saturating_add(d)).or(next_start).or(total.filter(|_| i + 1 == elements.len()));
            previous_end = end;
            let window = Window { dynamic, now, start: available.saturating_add(start), end: end.map(|e| available.saturating_add(e)), depth };
            periods.push(Period { id: period.attr("id").unwrap_or_else(|| i.to_string()), sets: sets(period, &base_of(period, &base0), &window) });
        }
        Some(Mpd { dynamic, refresh: root.attr("minimumUpdatePeriod").and_then(|d| duration(&d)), periods })
    }
}

fn sets(period: &Element, base: &Url, window: &Window) -> Vec<Set> {
    let mut sets = Vec::new();
    for set in period.elements().filter(|e| e.name() == "AdaptationSet") {
        let set_base = base_of(set, base);
        let mut kind = ["contentType", "mimeType"].iter().find_map(|a| set.attr(a)).map_or(Kind::Other, |v| kind_of(&v));
        let main = set.elements().any(|e| e.name() == "Role" && e.attr("value").as_deref() == Some("main"));
        let mut reps = Vec::new();
        for (i, rep) in set.elements().filter(|e| e.name() == "Representation").enumerate() {
            if kind == Kind::Other {
                kind = rep.attr("mimeType").map_or(Kind::Other, |m| kind_of(&m));
            }
            let id = rep.attr("id").unwrap_or_else(|| i.to_string());
            let bandwidth = rep.attr("bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0);
            let levels: Vec<&Element> = [rep.child("SegmentTemplate"), set.child("SegmentTemplate"), period.child("SegmentTemplate")].into_iter().flatten().collect();
            let rep_base = base_of(rep, &set_base);
            let template = Template(levels);
            let init = template.attr("initialization").and_then(|t| expand(&t, &id, bandwidth, 0, 0)).and_then(|t| rep_base.join(&t).ok()).map(|u| (u, None));
            let segments = if template.0.is_empty() { Vec::new() } else { segments(&template, &id, bandwidth, &rep_base, window) };
            reps.push(Rep {
                id,
                bandwidth,
                height: rep.attr("height").or_else(|| set.attr("height")).and_then(|h| h.parse().ok()).unwrap_or(0),
                kid: default_kid(rep).or_else(|| default_kid(set)),
                init,
                segments,
            });
        }
        sets.push(Set { kind, lang: set.attr("lang"), label: set.child("Label").map(|l| l.text().trim().to_string()).filter(|l| !l.is_empty()), main, reps });
    }
    sets
}

/// The segments a template offers in `window`: on a live stream, those already whole and still in the time-shift
/// buffer.
fn segments(template: &Template, id: &str, bandwidth: u64, base: &Url, window: &Window) -> Vec<Seg> {
    let Some(media) = template.attr("media") else { return Vec::new() };
    let timescale = template.number("timescale").unwrap_or(1).max(1);
    let offset = template.number("presentationTimeOffset").unwrap_or(0);
    let start_number = template.number("startNumber").unwrap_or(1);
    let clock = Clock { origin: window.start, offset, timescale };
    let limit = match (window.dynamic, window.end) {
        (true, Some(end)) => window.now.min(end),
        (true, None) => window.now,
        (false, end) => end.unwrap_or(i64::MAX),
    };
    let earliest = match (window.dynamic, window.depth) {
        (true, depth) => window.now.saturating_sub(depth.unwrap_or(LIVE_DEPTH)),
        (false, _) => i64::MIN,
    };
    let mut found = Vec::new();
    let mut push = |number: u64, time: u64, ticks: u64| {
        let start = clock.at(time.into());
        let end = clock.at(i128::from(time) + i128::from(ticks));
        if end > limit || end <= earliest {
            return end <= limit;
        }
        if found.len() >= MAX_SEGMENTS {
            return false;
        }
        if let Some(url) = expand(&media, id, bandwidth, number, time).and_then(|t| base.join(&t).ok()) {
            found.push(Seg { start, duration: end - start, url, range: None, clock, discontinuity: None });
        }
        true
    };
    if let Some(timeline) = template.0.iter().find_map(|e| e.child("SegmentTimeline")) {
        let entries: Vec<&Element> = timeline.elements().filter(|e| e.name() == "S").collect();
        let (mut time, mut number) = (offset, start_number);
        for (i, s) in entries.iter().enumerate() {
            let get = |name: &str| s.attr(name).and_then(|v| v.trim().parse::<i64>().ok());
            if let Some(t) = get("t") {
                time = t.max(0) as u64;
            }
            let Some(ticks) = get("d").filter(|d| *d > 0).map(|d| d as u64) else { break };
            let repeat = match get("r").unwrap_or(0) {
                r if r >= 0 => r as u64,
                _ => {
                    let until = entries.get(i + 1).and_then(|n| n.attr("t")).and_then(|t| t.trim().parse::<u64>().ok());
                    match until {
                        Some(until) => until.saturating_sub(time).div_ceil(ticks).saturating_sub(1),
                        None if limit == i64::MAX => 0,
                        None => {
                            let media_limit = i128::from(offset) + i128::from(limit.saturating_sub(window.start)) * i128::from(timescale) / i128::from(SECOND);
                            u64::try_from((media_limit - i128::from(time)).max(0) / i128::from(ticks)).unwrap_or(0).saturating_sub(1)
                        }
                    }
                }
            };
            let skipped = if earliest == i64::MIN {
                0
            } else {
                let media_earliest = i128::from(offset) + i128::from(earliest.saturating_sub(window.start)) * i128::from(timescale) / i128::from(SECOND);
                u64::try_from((media_earliest - i128::from(time)) / i128::from(ticks)).unwrap_or(0).saturating_sub(1).min(repeat)
            };
            let (Some(skipped_time), Some(skipped_number)) = (skipped.checked_mul(ticks).and_then(|t| time.checked_add(t)), number.checked_add(skipped)) else { return found };
            (time, number) = (skipped_time, skipped_number);
            for _ in skipped..=repeat {
                if !push(number, time, ticks) {
                    return found;
                }
                let (Some(next_time), Some(next_number)) = (time.checked_add(ticks), number.checked_add(1)) else { return found };
                (time, number) = (next_time, next_number);
            }
        }
    } else if let Some(ticks) = template.number("duration").filter(|d| *d > 0) {
        let length = i128::from(ticks) * i128::from(SECOND) / i128::from(timescale);
        let first = if earliest == i64::MIN { 0 } else { (i128::from(earliest.saturating_sub(window.start)) / length.max(1)).max(0) as u64 };
        let count = if limit == i64::MAX { 0 } else { (i128::from(limit.saturating_sub(window.start)) / length.max(1)).max(0) as u64 };
        for k in first..count {
            let (Some(number), Some(time)) = (start_number.checked_add(k), k.checked_mul(ticks).and_then(|t| offset.checked_add(t))) else { break };
            if !push(number, time, ticks) {
                break;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_dates_read_as_iso_8601_says() {
        assert_eq!(duration("PT23238H"), Some(23238 * 3600 * SECOND));
        assert_eq!(duration("PT1M2.5S"), Some(62_500_000));
        assert_eq!(duration("P1DT1S"), Some(86_401 * SECOND));
        assert_eq!(duration("PT"), Some(0));
        assert_eq!(duration("1S"), None);
        assert_eq!(date_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(date_time("1970-01-01T00:00:00.000000+00:00"), Some(0));
        assert_eq!(date_time("2026-11-29T14:53:59.5Z"), Some(1_795_964_039_500_000));
        assert_eq!(date_time("1970-01-01T01:00:00+01:00"), Some(0));
    }

    #[test]
    fn templates_fill_in_their_identifiers() {
        assert_eq!(expand("s_$RepresentationID$_$Number%05d$.m4s", "v1", 5, 42, 0).as_deref(), Some("s_v1_00042.m4s"));
        assert_eq!(expand("$Time$-$Bandwidth$$$", "v", 900, 1, 7).as_deref(), Some("7-900$"));
        assert_eq!(expand("$Unknown$", "v", 0, 0, 0), None);
    }

    const LIVE: &str = r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="dynamic" availabilityStartTime="1970-01-01T00:00:00Z" minimumUpdatePeriod="PT2S" timeShiftBufferDepth="PT10S">
  <Period id="p" start="PT100S">
    <AdaptationSet contentType="video" mimeType="video/mp4">
      <ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc" cenc:default_KID="05050505-0505-0505-0505-050505050505"/>
      <SegmentTemplate timescale="1000" media="v_$RepresentationID$_$Number$.mp4" initialization="v_$RepresentationID$_init.mp4" startNumber="10" presentationTimeOffset="5000">
        <SegmentTimeline><S t="5000" d="2000" r="-1"/></SegmentTimeline>
      </SegmentTemplate>
      <Representation id="hd" bandwidth="5000000" height="1080"/>
      <Representation id="sd" bandwidth="1000000" height="540"/>
    </AdaptationSet>
    <AdaptationSet contentType="audio" lang="fr">
      <Role schemeIdUri="urn:mpeg:dash:role:2011" value="main"/>
      <Label>LV</Label>
      <SegmentTemplate timescale="48000" media="a_$Time$.mp4" initialization="a_init.mp4" duration="96000" startNumber="1"/>
      <Representation id="a" bandwidth="128000"/>
    </AdaptationSet>
  </Period>
</MPD>"#;

    #[test]
    fn live_templates_offer_what_is_whole_and_still_in_the_buffer() {
        let url = Url::parse("https://cdn.test/live/manifest.mpd").unwrap();
        let mpd = Mpd::parse(LIVE, &url, 111 * SECOND).unwrap();
        assert!(mpd.dynamic);
        assert_eq!(mpd.refresh, Some(2 * SECOND));
        let sets = &mpd.periods[0].sets;
        let video = &sets[0];
        assert_eq!((video.kind, video.reps.len(), video.reps[0].height, video.reps[0].kid), (Kind::Video, 2, 1080, Some([5; 16])));
        assert_eq!(video.reps[1].init.as_ref().map(|(u, _)| u.as_str()), Some("https://cdn.test/live/v_sd_init.mp4"));
        let starts: Vec<(i64, &str)> = video.reps[0].segments.iter().map(|s| (s.start / SECOND, s.url.path())).collect();
        assert_eq!(starts, vec![(100, "/live/v_hd_10.mp4"), (102, "/live/v_hd_11.mp4"), (104, "/live/v_hd_12.mp4"), (106, "/live/v_hd_13.mp4"), (108, "/live/v_hd_14.mp4")], "whole by 111 s, ending after 101 s");
        assert_eq!(video.reps[0].segments[0].clock.at(7000), 102 * SECOND);
        assert_eq!(video.reps[0].segments[0].clock.sample(630_000, 90_000), 102 * SECOND, "in the track's own timescale");
        let audio = &sets[1];
        assert_eq!((audio.kind, audio.lang.as_deref(), audio.label.as_deref(), audio.main), (Kind::Audio, Some("fr"), Some("LV"), true));
        let starts: Vec<(i64, &str)> = audio.reps[0].segments.iter().map(|s| (s.start / SECOND, s.url.path())).collect();
        assert_eq!(starts, vec![(100, "/live/a_0.mp4"), (102, "/live/a_96000.mp4"), (104, "/live/a_192000.mp4"), (106, "/live/a_288000.mp4"), (108, "/live/a_384000.mp4")]);
    }

    #[test]
    fn static_timelines_list_every_segment() {
        let text = r#"<MPD type="static" mediaPresentationDuration="PT6S"><Period><AdaptationSet mimeType="video/mp4"><SegmentTemplate timescale="10" media="$Number$.m4s"><SegmentTimeline><S d="20" r="2"/></SegmentTimeline></SegmentTemplate><Representation id="v"/></AdaptationSet></Period></MPD>"#;
        let mpd = Mpd::parse(text, &Url::parse("https://cdn.test/vod.mpd").unwrap(), 0).unwrap();
        let segments = &mpd.periods[0].sets[0].reps[0].segments;
        assert_eq!(segments.iter().map(|s| (s.start, s.url.path())).collect::<Vec<_>>(), vec![(0, "/1.m4s"), (2 * SECOND, "/2.m4s"), (4 * SECOND, "/3.m4s")]);
    }

    #[test]
    fn manifests_naming_endless_segments_list_a_bounded_number() {
        let url = Url::parse("https://cdn.test/live.mpd").unwrap();
        let rep = |mpd: &Mpd| mpd.periods[0].sets[0].reps[0].segments.clone();
        let endless = r#"<MPD type="static"><Period><AdaptationSet mimeType="video/mp4"><SegmentTemplate timescale="10" media="$Number%0999999999d$.m4s"><SegmentTimeline><S d="1" r="1000000000000"/></SegmentTimeline></SegmentTemplate><Representation id="v"/></AdaptationSet></Period></MPD>"#;
        let segments = rep(&Mpd::parse(endless, &url, 0).unwrap());
        assert_eq!((segments.len(), segments[0].url.path()), (MAX_SEGMENTS, "/00000000000000000001.m4s"));

        let now = 1_700_000_000 * SECOND;
        let numbered = r#"<MPD type="dynamic" availabilityStartTime="1970-01-01T00:00:00Z"><Period start="PT0S"><AdaptationSet mimeType="video/mp4"><SegmentTemplate timescale="1" duration="2" media="$Number$.m4s"/><Representation id="v"/></AdaptationSet></Period></MPD>"#;
        let segments = rep(&Mpd::parse(numbered, &url, now).unwrap());
        assert_eq!(segments.len() as i64, LIVE_DEPTH / (2 * SECOND));
        assert!(segments.iter().all(|s| s.start + s.duration <= now && s.start + s.duration > now - LIVE_DEPTH));

        let repeated = r#"<MPD type="dynamic" availabilityStartTime="1970-01-01T00:00:00Z"><Period start="PT0S"><AdaptationSet mimeType="video/mp4"><SegmentTemplate timescale="1" media="$Time$.m4s"><SegmentTimeline><S t="0" d="1" r="1000000000000000"/></SegmentTimeline></SegmentTemplate><Representation id="v"/></AdaptationSet></Period></MPD>"#;
        let segments = rep(&Mpd::parse(repeated, &url, now).unwrap());
        assert_eq!(segments.len() as i64, LIVE_DEPTH / SECOND);
    }
}
