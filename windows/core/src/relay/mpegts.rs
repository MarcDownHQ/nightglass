//! MPEG-TS read packet by packet: the time stamps of its PES packets, and a progressive stream cut into chunks on a grid
//! of the broadcaster's clock, the same bytes whoever fetched the stream and wherever they joined it.

use std::collections::BTreeMap;

use bytes::Bytes;

use super::pool::{Held, SEGMENT_MAX};

pub(super) const PACKET: usize = 188;
const SYNC: u8 = 0x47;
/// The 90 kHz time stamps wrap past 33 bits.
const WRAP: i64 = 1 << 33;
/// A chunk of a progressive stream, on the broadcaster's clock: chunks start on multiples of it.
pub(super) const GRID_MS: i64 = 2_000;
/// The stream types of video in a program map: MPEG-1, MPEG-2, MPEG-4 Part 2, H.264, HEVC, VVC, AVS, Dirac and VC-1.
const VIDEO: [u8; 9] = [0x01, 0x02, 0x10, 0x1b, 0x24, 0x33, 0x42, 0xd1, 0xea];

type Packet = [u8; PACKET];

/// The time stamp of the first PES packet in the first bytes of an MPEG-TS segment, in microseconds.
pub(super) fn first_pts(ts: &[u8]) -> Option<i64> {
    ts.as_chunks::<PACKET>().0.iter().take_while(|p| p[0] == SYNC).find_map(pes_pts).map(|pts| pts * 100 / 9)
}

/// The 90 kHz presentation time stamp of the PES packet `packet` starts.
fn pes_pts(packet: &Packet) -> Option<i64> {
    pes_times(packet).map(|(pts, _)| pts)
}

/// The 90 kHz time stamps of the PES packet `packet` starts: when it is shown, and when it is decoded, which rises
/// packet after packet where the first can step back.
fn pes_times(packet: &Packet) -> Option<(i64, i64)> {
    if packet[1] & 0x40 == 0 {
        return None;
    }
    let pes = packet.get(payload(packet)?..).filter(|p| p.len() >= 14 && p[..3] == [0, 0, 1] && p[7] & 0x80 != 0)?;
    let stamp = |at: usize| {
        let b = |i: usize| i64::from(pes[at + i]);
        ((b(0) >> 1) & 7) << 30 | b(1) << 22 | (b(2) >> 1) << 15 | b(3) << 7 | b(4) >> 1
    };
    let pts = stamp(9);
    let dts = if pes[7] & 0x40 != 0 && pes.len() >= 19 { stamp(14) } else { pts };
    Some((pts, dts))
}

fn payload(packet: &Packet) -> Option<usize> {
    match (packet[3] >> 4) & 3 {
        1 => Some(4),
        3 => Some(5 + usize::from(packet[4])),
        _ => None,
    }
}

fn pid(packet: &Packet) -> u16 {
    pid_at(&packet[1..])
}

fn pid_at(bytes: &[u8]) -> u16 {
    u16::from(bytes[0] & 0x1f) << 8 | u16::from(bytes[1])
}

/// The PSI section `table` that starts in `packet`, without its CRC, when it fits.
fn section(packet: &Packet, table: u8) -> Option<&[u8]> {
    if packet[1] & 0x40 == 0 {
        return None;
    }
    let at = payload(packet)?;
    let start = at + 1 + usize::from(*packet.get(at)?);
    let section = packet.get(start..)?;
    let length = usize::from(u16::from(*section.get(1)? & 0x0f) << 8 | u16::from(*section.get(2)?));
    section.get(..(3 + length).checked_sub(4)?).filter(|s| s.len() >= 12 && s[0] == table)
}

/// The 90 kHz time stamp `pts` on the broadcaster's clock: the value it stands for nearest to `now_ms`, in ticks since
/// the epoch. Every member's clock is well within the half day of a wrap, so they all read the same.
fn on_clock(pts: i64, now_ms: i64) -> i64 {
    let now = now_ms.saturating_mul(90);
    pts + (now - pts + WRAP / 2).div_euclid(WRAP) * WRAP
}

/// A progressive MPEG-TS cut into chunks as it comes: at the first PES packet of its first video stream decoded past
/// each line of a `GRID_MS` grid on the broadcaster's clock, each chunk named by its line and led by the newest PAT and
/// program maps before it. The first chunk starts at the first line crossed, so two connections to the same stream give
/// the same chunks from where both have it. The lines only go forward: a stream whose clock steps back further than a
/// line starts over from there, as if joined there.
#[derive(Default)]
pub(super) struct Chunker {
    /// Bytes not yet a whole packet, or not yet in step with the packets.
    pending: Vec<u8>,
    in_step: bool,
    pat: Option<Packet>,
    /// The program maps the PAT names, by PID, and the newest of each.
    maps: BTreeMap<u16, Option<Packet>>,
    /// The PID whose PES packets cut the stream.
    cutting: Option<u16>,
    /// The line the stream is past, in milliseconds since the epoch.
    line: Option<i64>,
    /// The chunk being gathered: None before the first line crossed, and after bytes were lost.
    body: Option<Vec<u8>>,
    /// From the stream's time stamps to the broadcaster's clock, in ticks.
    shift: Option<i64>,
}

/// Where a stream has come to in the chunk of `line`.
pub(super) struct Within {
    pub(super) line: i64,
    /// How far into that chunk's bytes, its tables included, when none of them were lost.
    pub(super) at: Option<usize>,
    /// How far into a packet.
    pub(super) torn: usize,
}

impl Chunker {
    /// The chunks `data` completes, with the time now in milliseconds since the epoch.
    pub(super) fn push(&mut self, data: &[u8], now_ms: i64) -> Vec<(Held, Bytes)> {
        self.pending.extend_from_slice(data);
        let mut chunks = Vec::new();
        let mut at = 0;
        loop {
            if !self.in_step {
                let rest = &self.pending[at..];
                match (0..rest.len().saturating_sub(2 * PACKET)).find(|&i| (0..3).all(|n| rest[i + n * PACKET] == SYNC)) {
                    Some(i) => {
                        at += i;
                        self.in_step = true;
                    }
                    None => {
                        at = at.max(self.pending.len().saturating_sub(2 * PACKET));
                        break;
                    }
                }
            }
            let Some(packet) = self.pending.get(at..at + PACKET) else { break };
            let packet: Packet = packet.try_into().expect("a packet");
            if packet[0] != SYNC {
                self.in_step = false;
                self.body = None;
                continue;
            }
            at += PACKET;
            chunks.extend(self.packet(&packet, now_ms));
        }
        self.pending.drain(..at);
        chunks
    }

    /// Microseconds from the stream's time stamps to the broadcaster's clock, once one came: a `StreamClock`'s.
    pub(super) fn offset(&self) -> Option<i64> {
        Some((self.shift? * 100).div_euclid(9))
    }

    /// Where the stream has come to in the chunk being gathered, once a line was crossed.
    pub(super) fn within(&self) -> Option<Within> {
        let partial = if self.in_step { self.pending.len() } else { 0 };
        Some(Within { line: self.line?, at: self.body.as_ref().map(|body| body.len() + partial), torn: partial })
    }

    fn packet(&mut self, packet: &Packet, now_ms: i64) -> Option<(Held, Bytes)> {
        let pid = pid(packet);
        let mut done = None;
        if Some(pid) == self.cutting
            && let Some((_, dts)) = pes_times(packet)
        {
            let ticks = on_clock(dts, now_ms);
            self.shift.get_or_insert(ticks - dts);
            let line = ticks.div_euclid(90).div_euclid(GRID_MS) * GRID_MS;
            match self.line {
                Some(at) if line <= at && line >= at - GRID_MS => {}
                Some(at) if line < at => {
                    self.body = None;
                    self.line = Some(line);
                }
                _ => {
                    if let (Some(id), Some(body)) = (self.line, self.body.take()) {
                        done = Some((Held { id, duration: GRID_MS as u32 }, Bytes::from(body)));
                    }
                    self.body = self.line.and_then(|_| self.tables());
                    self.line = Some(line);
                }
            }
        }
        if let Some(body) = &mut self.body {
            if body.len() + PACKET > SEGMENT_MAX {
                self.body = None;
            } else {
                body.extend_from_slice(packet);
            }
        }
        if pid == 0 {
            self.read_pat(packet);
        } else if self.maps.contains_key(&pid) {
            self.read_map(pid, packet);
        }
        done
    }

    /// The newest PAT and program maps, once all came.
    fn tables(&self) -> Option<Vec<u8>> {
        let mut tables = Vec::from(self.pat?);
        for map in self.maps.values() {
            tables.extend_from_slice(map.as_ref()?);
        }
        Some(tables)
    }

    fn read_pat(&mut self, packet: &Packet) {
        let Some(section) = section(packet, 0x00) else { return };
        let maps: Vec<u16> = section[8..].as_chunks::<4>().0.iter().filter(|p| p[..2] != [0, 0]).map(|p| pid_at(&p[2..])).collect();
        self.pat = Some(*packet);
        if !self.maps.keys().eq(maps.iter()) {
            self.maps = maps.into_iter().map(|pid| (pid, None)).collect();
            self.cutting = None;
        }
    }

    fn read_map(&mut self, pid: u16, packet: &Packet) {
        let Some(section) = section(packet, 0x02) else { return };
        self.maps.insert(pid, Some(*packet));
        if self.maps.keys().next() != Some(&pid) {
            return;
        }
        let info = usize::from(u16::from(section[10] & 0x0f) << 8 | u16::from(section[11]));
        let mut streams = Vec::new();
        let mut rest = section.get(12 + info..).unwrap_or_default();
        while let [kind, a, b, c, d, more @ ..] = rest {
            streams.push((*kind, pid_at(&[*a, *b])));
            rest = more.get(usize::from(u16::from(c & 0x0f) << 8 | u16::from(*d))..).unwrap_or_default();
        }
        self.cutting = streams.iter().find(|(kind, _)| VIDEO.contains(kind)).or(streams.first()).map(|&(_, pid)| pid);
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{AUDIO_PID, MAP, NOW_MS, SECOND_MAP, Shape, VIDEO_PID, pat, pmt, shaped, stream};
    use super::*;

    fn cut(ts: &[u8], piece: usize) -> Vec<(Held, Bytes)> {
        let mut chunker = Chunker::default();
        ts.chunks(piece).flat_map(|data| chunker.push(data, NOW_MS)).collect()
    }

    #[test]
    fn two_connections_from_different_points_cut_the_same_chunks() {
        let ts = stream(1_000_000, 16);
        let early = cut(&ts, 1_316);
        let late = cut(&ts[188 * 500 + 57..], 4_000);
        assert!(early.len() >= 4 && late.len() >= 2, "{} and {}", early.len(), late.len());
        assert!(late.iter().all(|chunk| early.contains(chunk)), "the same names and the same bytes");
        let ids: Vec<i64> = early.iter().map(|(held, _)| held.id).collect();
        assert!(ids.iter().all(|id| id % GRID_MS == 0), "{ids:?}");
        assert!(ids.windows(2).all(|w| w[1] - w[0] == GRID_MS), "{ids:?}");
    }

    #[test]
    fn a_chunk_starts_with_the_tables_then_the_picture_past_its_line() {
        let ts = stream(1_000_000, 6);
        let (held, body) = &cut(&ts, 188)[0];
        assert_eq!(body.len() % PACKET, 0);
        assert_eq!(body[4..PACKET], pat(0)[4..], "the PAT");
        assert_eq!(body[PACKET + 4..2 * PACKET], pmt(0)[4..], "then the program map");
        let first: &Packet = body[2 * PACKET..3 * PACKET].try_into().unwrap();
        assert_eq!(pid(first), VIDEO_PID);
        let shown = on_clock(pes_pts(first).unwrap(), NOW_MS).div_euclid(90);
        assert!(shown >= held.id && shown < held.id + 40, "{shown} for {}", held.id);
        assert_eq!(first_pts(body).map(|pts| pts / 1000), Some(pes_pts(first).unwrap() / 90), "found by a follower's feed");
    }

    #[test]
    fn the_clock_is_the_same_across_a_wrap_of_the_time_stamps() {
        let ts = stream(WRAP - 90_000 * 3, 8);
        let ids: Vec<i64> = cut(&ts, 777).iter().map(|(held, _)| held.id).collect();
        assert!(ids.len() >= 3);
        assert!(ids.windows(2).all(|w| w[1] - w[0] == GRID_MS), "{ids:?}");
        assert!(ids.iter().all(|id| (id - NOW_MS).abs() < WRAP / 90), "near now: {ids:?}");
    }

    #[test]
    fn the_offset_maps_the_stream_s_time_stamps_near_now() {
        let mut chunker = Chunker::default();
        assert_eq!(chunker.offset(), None);
        chunker.push(&stream(1_000_000, 1), NOW_MS);
        let offset = chunker.offset().unwrap();
        let shown = (offset + 1_000_000 * 100 / 9) / 1000;
        assert!((shown - NOW_MS).abs() <= WRAP / 90 / 2, "{shown}");
        assert_eq!(chunker.within().map(|within| within.line), Some(on_clock(1_000_000 + 24 * 3_600, NOW_MS).div_euclid(90).div_euclid(GRID_MS) * GRID_MS));
    }

    #[test]
    fn bytes_lost_drop_the_chunk_they_fell_in() {
        let ts = stream(1_000_000, 10);
        let whole = cut(&ts, 188);
        let mut torn = ts.clone();
        torn.drain(188 * 300..188 * 300 + 100);
        let chunks = cut(&torn, 188);
        assert!(chunks.iter().all(|chunk| whole.contains(chunk)), "only whole chunks");
        assert_eq!(chunks.len() + 1, whole.len(), "the one torn is gone");
    }

    #[test]
    fn what_is_not_a_transport_stream_gives_nothing() {
        assert!(cut(&[0u8; 10_000], 333).is_empty());
        assert!(cut(b"#EXTM3U\n#EXTINF:5,\na.ts\n", 4).is_empty());
    }

    /// The chunks of `ts`, the same for a member that joined a third of the way in, between two packets.
    fn agreed(ts: &[u8]) -> Vec<(Held, Bytes)> {
        let early = cut(ts, 1_316);
        let late = cut(&ts[ts.len() / 3 + 57..], 4_000);
        assert!(!late.is_empty(), "the late member has chunks too");
        assert!(late.iter().all(|chunk| early.contains(chunk)), "the same names and the same bytes");
        early
    }

    fn ids(chunks: &[(Held, Bytes)]) -> Vec<i64> {
        chunks.iter().map(|(held, _)| held.id).collect()
    }

    /// Packet `n` of `body`.
    fn nth(body: &[u8], n: usize) -> &Packet {
        body[n * PACKET..(n + 1) * PACKET].try_into().unwrap()
    }

    fn on_lines(ids: &[i64]) -> bool {
        ids.windows(2).all(|w| w[1] - w[0] == GRID_MS)
    }

    type Check = Box<dyn Fn(&[(Held, Bytes)])>;

    #[test]
    fn members_cut_the_same_chunks_whatever_the_shape_of_the_stream() {
        let plain = cut(&stream(1_000_000, 10), 188);
        let filled = (pes_pts(nth(&plain[1].1, 2)).unwrap() - 1_000_000) / 3_600;
        let (before, too_large, after) = (plain[0].0.id, plain[1].0.id, plain[2].0.id);
        let cases: Vec<(&str, Shape, Check)> = vec![
            (
                "pictures reordered",
                Shape { reordered: true, ..Shape::default() },
                Box::new(|chunks| {
                    let ids = ids(chunks);
                    assert!(on_lines(&ids), "one chunk a line: {ids:?}");
                    for (held, body) in chunks {
                        let (_, dts) = pes_times(nth(body, 2)).unwrap();
                        let decoded = on_clock(dts, NOW_MS).div_euclid(90);
                        assert!(decoded >= held.id && decoded < held.id + 40, "{decoded} for {}", held.id);
                    }
                }),
            ),
            (
                "no video",
                Shape { video_type: 0x06, ..Shape::default() },
                Box::new(|chunks| {
                    assert!(on_lines(&ids(chunks)));
                    assert!(chunks.iter().all(|(_, body)| pid(nth(body, 2)) == AUDIO_PID), "cut on the first stream");
                }),
            ),
            (
                "the video moved to another PID",
                Shape { video_moves: Some((120, 0x103)), ..Shape::default() },
                Box::new(|chunks| {
                    assert!(on_lines(&ids(chunks)));
                    assert_eq!(pid(nth(&chunks.last().unwrap().1, 2)), 0x103, "cut on the video where it went");
                }),
            ),
            (
                "a second program, its map late",
                Shape { second_program: Some((100, 150)), ..Shape::default() },
                Box::new(|chunks| {
                    let ids = ids(chunks);
                    assert_eq!(ids.windows(2).filter(|w| w[1] - w[0] == 2 * GRID_MS).count(), 1, "the line with no whole tables skipped: {ids:?}");
                    let body = &chunks.last().unwrap().1;
                    assert_eq!([0, 1, 2].map(|n| pid(nth(body, n))), [0, MAP, SECOND_MAP], "led by the new PAT and both maps");
                }),
            ),
            (
                "a chunk too large",
                Shape { filler: Some((filled..filled + 50, 3_600)), ..Shape::default() },
                Box::new(move |chunks| {
                    let ids = ids(chunks);
                    assert!(ids.contains(&before) && ids.contains(&after) && !ids.contains(&too_large), "{ids:?}");
                }),
            ),
            (
                "the clock stepping back",
                Shape { steps_back: Some((100, 90_000 * 20)), ..Shape::default() },
                Box::new(|chunks| {
                    let ids = ids(chunks);
                    let back = ids.windows(2).position(|w| w[1] < w[0]).expect("a step back");
                    assert!(on_lines(&ids[..=back]) && on_lines(&ids[back + 1..]), "started over from there: {ids:?}");
                }),
            ),
        ];
        for (name, shape, check) in cases {
            println!("{name}");
            check(&agreed(&shaped(1_000_000, 10, &shape)));
        }
    }
}
