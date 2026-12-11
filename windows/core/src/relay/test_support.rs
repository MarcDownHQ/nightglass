//! Fixtures the relay's test modules share: MPEG-TS streams built packet by packet.

use std::ops::Range;

const PACKET: usize = 188;
const SYNC: u8 = 0x47;
const WRAP: i64 = 1 << 33;

pub(super) const MAP: u16 = 0x100;
pub(super) const VIDEO_PID: u16 = 0x101;
pub(super) const AUDIO_PID: u16 = 0x102;
pub(super) const SECOND_MAP: u16 = 0x200;
const SECOND_AUDIO_PID: u16 = 0x202;
/// 2026-12-08T20:00:00Z.
pub(super) const NOW_MS: i64 = 1_796_760_000_000;

/// The ways a stream of `shaped` departs from the plainest one.
#[derive(Clone)]
pub(super) struct Shape {
    /// Pictures in decoding order, each reference picture shown after the two that follow it: the presentation time
    /// stamps step back.
    pub(super) reordered: bool,
    /// The stream type its program map gives the video.
    pub(super) video_type: u8,
    /// From this picture on, the video on this PID.
    pub(super) video_moves: Option<(i64, u16)>,
    /// From the first picture on, the PAT names a second program, whose map comes from the second picture on.
    pub(super) second_program: Option<(i64, i64)>,
    /// Over these pictures, each this many packets more.
    pub(super) filler: Option<(Range<i64>, usize)>,
    /// From this picture on, the time stamps this many ticks earlier.
    pub(super) steps_back: Option<(i64, i64)>,
}

impl Default for Shape {
    fn default() -> Self {
        Shape { reordered: false, video_type: 0x1b, video_moves: None, second_program: None, filler: None, steps_back: None }
    }
}

fn header(pid: u16, start: bool, counter: u8) -> Vec<u8> {
    vec![SYNC, u8::from(start) << 6 | (pid >> 8) as u8, pid as u8, 0x10 | (counter & 0x0f)]
}

fn table(pid: u16, counter: u8, section: &[u8]) -> Vec<u8> {
    let mut packet = header(pid, true, counter);
    packet.push(0);
    packet.extend_from_slice(section);
    packet.extend_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
    packet.resize(PACKET, 0xff);
    packet
}

fn pat_of(counter: u8, maps: &[u16]) -> Vec<u8> {
    let mut section = vec![0x00, 0xb0, (5 + 4 * maps.len() + 4) as u8, 0, 1, 0xc1, 0, 0];
    for (program, map) in (1u8..).zip(maps) {
        section.extend_from_slice(&[0, program, 0xe0 | (map >> 8) as u8, *map as u8]);
    }
    table(0, counter, &section)
}

pub(super) fn pat(counter: u8) -> Vec<u8> {
    pat_of(counter, &[MAP])
}

fn pmt_of(map: u16, counter: u8, streams: &[(u8, u16)]) -> Vec<u8> {
    let pcr = streams.last().map_or(0x1fff, |&(_, pid)| pid);
    let mut section = vec![0x02, 0xb0, (9 + 5 * streams.len() + 4) as u8, 0, 1, 0xc1, 0, 0, 0xe0 | (pcr >> 8) as u8, pcr as u8, 0xf0, 0];
    for &(kind, pid) in streams {
        section.extend_from_slice(&[kind, 0xe0 | (pid >> 8) as u8, pid as u8, 0xf0, 0]);
    }
    table(map, counter, &section)
}

pub(super) fn pmt(counter: u8) -> Vec<u8> {
    pmt_of(MAP, counter, &[(0x0f, AUDIO_PID), (0x1b, VIDEO_PID)])
}

fn stamp(prefix: u8, ticks: i64) -> [u8; 5] {
    let t = ticks.rem_euclid(WRAP);
    [prefix | ((t >> 29) & 0x0e) as u8, (t >> 22) as u8, 0x01 | ((t >> 14) & 0xfe) as u8, (t >> 7) as u8, 0x01 | ((t << 1) & 0xfe) as u8]
}

fn pes(pid: u16, counter: u8, pts: i64, dts: Option<i64>, fill: u8) -> Vec<u8> {
    let mut packet = header(pid, true, counter);
    match dts {
        None => {
            packet.extend_from_slice(&[0x00, 0x00, 0x01, 0xe0, 0x00, 0x00, 0x80, 0x80, 0x05]);
            packet.extend_from_slice(&stamp(0x21, pts));
        }
        Some(dts) => {
            packet.extend_from_slice(&[0x00, 0x00, 0x01, 0xe0, 0x00, 0x00, 0x80, 0xc0, 0x0a]);
            packet.extend_from_slice(&stamp(0x31, pts));
            packet.extend_from_slice(&stamp(0x11, dts));
        }
    }
    packet.resize(PACKET, fill);
    packet
}

fn more(pid: u16, counter: u8, fill: u8) -> Vec<u8> {
    let mut packet = header(pid, false, counter);
    packet.resize(PACKET, fill);
    packet
}

/// `seconds` of a stream at 25 pictures a second from `pts`: each picture three packets and a sound packet, the
/// tables every ten pictures.
pub(super) fn stream(pts: i64, seconds: i64) -> Vec<u8> {
    shaped(pts, seconds, &Shape::default())
}

/// `stream`, shaped by `shape`.
pub(super) fn shaped(pts: i64, seconds: i64, shape: &Shape) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in 0..seconds * 25 {
        let counter = frame as u8;
        let video = shape.video_moves.filter(|&(from, _)| frame >= from).map_or(VIDEO_PID, |(_, pid)| pid);
        if frame % 10 == 0 {
            match shape.second_program {
                Some((from, map_from)) if frame >= from => {
                    out.extend(pat_of(counter, &[MAP, SECOND_MAP]));
                    out.extend(pmt_of(MAP, counter, &[(0x0f, AUDIO_PID), (shape.video_type, video)]));
                    if frame >= map_from {
                        out.extend(pmt_of(SECOND_MAP, counter, &[(0x0f, SECOND_AUDIO_PID)]));
                    }
                }
                _ => {
                    out.extend(pat(counter));
                    out.extend(pmt_of(MAP, counter, &[(0x0f, AUDIO_PID), (shape.video_type, video)]));
                }
            }
        }
        let back = shape.steps_back.filter(|&(from, _)| frame >= from).map_or(0, |(_, ticks)| ticks);
        let at = pts + frame * 3_600 - back;
        let (shown, decoded) = if shape.reordered {
            let picture = if frame % 3 == 0 { frame + 2 } else { frame - 1 };
            let shown = pts + (picture + 1) * 3_600 - back;
            (shown, Some(at).filter(|&at| at != shown))
        } else {
            (at, None)
        };
        let video_counter = counter.wrapping_mul(3);
        out.extend(pes(video, video_counter, shown, decoded, frame as u8));
        out.extend(more(video, video_counter.wrapping_add(1), frame as u8));
        out.extend(pes(AUDIO_PID, counter, at + 1_000, None, 0x55));
        out.extend(more(video, video_counter.wrapping_add(2), frame as u8));
        if let Some((pictures, packets)) = &shape.filler
            && pictures.contains(&frame)
        {
            for n in 0..*packets {
                out.extend(more(video, video_counter.wrapping_add(3).wrapping_add(n as u8), frame as u8));
            }
        }
    }
    out
}
