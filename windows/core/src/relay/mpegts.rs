//! MPEG-TS read packet by packet.

/// The time stamp of the first PES packet in the first bytes of an MPEG-TS segment, in microseconds.
pub(super) fn first_pts(ts: &[u8]) -> Option<i64> {
    for packet in ts.as_chunks::<188>().0.iter().take_while(|p| p[0] == 0x47) {
        if packet[1] & 0x40 == 0 {
            continue;
        }
        let at = match (packet[3] >> 4) & 3 {
            1 => 4,
            3 => 5 + packet[4] as usize,
            _ => continue,
        };
        let Some(pes) = packet.get(at..).filter(|p| p.len() >= 14 && p[..3] == [0, 0, 1] && p[7] & 0x80 != 0) else { continue };
        let b = |i: usize| i64::from(pes[i]);
        let pts = ((b(9) >> 1) & 7) << 30 | b(10) << 22 | (b(11) >> 1) << 15 | b(12) << 7 | b(13) >> 1;
        return Some(pts * 100 / 9);
    }
    None
}
