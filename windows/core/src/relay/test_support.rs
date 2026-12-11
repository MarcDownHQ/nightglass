//! Fixtures the relay's test modules share: MPEG-TS streams built packet by packet.

const PACKET: usize = 188;
const SYNC: u8 = 0x47;
const WRAP: i64 = 1 << 33;

const MAP: u16 = 0x100;
pub(super) const VIDEO_PID: u16 = 0x101;
const AUDIO_PID: u16 = 0x102;
/// 2026-12-08T20:00:00Z.
pub(super) const NOW_MS: i64 = 1_796_760_000_000;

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

pub(super) fn pat(counter: u8) -> Vec<u8> {
    let length = 5 + 4 + 4;
    table(0, counter, &[0x00, 0xb0, length, 0, 1, 0xc1, 0, 0, 0, 1, 0xe0 | (MAP >> 8) as u8, MAP as u8])
}

pub(super) fn pmt(counter: u8) -> Vec<u8> {
    let streams = [0x0f, 0xe0 | (AUDIO_PID >> 8) as u8, AUDIO_PID as u8, 0xf0, 0, 0x1b, 0xe0 | (VIDEO_PID >> 8) as u8, VIDEO_PID as u8, 0xf0, 0];
    let mut section = vec![0x02, 0xb0, (9 + streams.len() + 4) as u8, 0, 1, 0xc1, 0, 0, 0xe0 | (VIDEO_PID >> 8) as u8, VIDEO_PID as u8, 0xf0, 0];
    section.extend_from_slice(&streams);
    table(MAP, counter, &section)
}

fn pes(pid: u16, counter: u8, pts: i64, fill: u8) -> Vec<u8> {
    let pts = pts.rem_euclid(WRAP);
    let stamp = [0x21 | ((pts >> 29) & 0x0e) as u8, (pts >> 22) as u8, 0x01 | ((pts >> 14) & 0xfe) as u8, (pts >> 7) as u8, 0x01 | ((pts << 1) & 0xfe) as u8];
    let mut packet = header(pid, true, counter);
    packet.extend_from_slice(&[0x00, 0x00, 0x01, 0xe0, 0x00, 0x00, 0x80, 0x80, 0x05]);
    packet.extend_from_slice(&stamp);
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
    let mut out = Vec::new();
    for frame in 0..seconds * 25 {
        let counter = frame as u8;
        if frame % 10 == 0 {
            out.extend(pat(counter));
            out.extend(pmt(counter));
        }
        let at = pts + frame * 3_600;
        out.extend(pes(VIDEO_PID, counter.wrapping_mul(3), at, frame as u8));
        out.extend(more(VIDEO_PID, counter.wrapping_mul(3).wrapping_add(1), frame as u8));
        out.extend(pes(AUDIO_PID, counter, at + 1_000, 0x55));
        out.extend(more(VIDEO_PID, counter.wrapping_mul(3).wrapping_add(2), frame as u8));
    }
    out
}
