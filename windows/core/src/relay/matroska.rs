//! A live Matroska stream (EBML, matroska.org): uncompressed pictures and compressed sound, each block in a cluster of
//! its own, the segment of unknown size. What mpv demuxes when the CDM has decoded the video itself.

use nightglass_drm::decode::{Chroma, PixelFormat};
use nightglass_drm::mp4::Colour;

/// One track of the stream, numbered from 1 in the order given.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Track {
    /// Planar pictures, laid out as `format` says.
    Video { width: u32, height: u32, format: PixelFormat, colour: Colour },
    Audio { codec: &'static str, private: Vec<u8>, channels: u16, rate: u32, language: Option<String>, name: Option<String>, default: bool },
}

impl Track {
    /// The Matroska codec of an MP4 sound sample entry, with its private data, when it can go in as is.
    pub fn audio_codec(format: &[u8; 4], config: &[u8]) -> Option<(&'static str, Vec<u8>)> {
        match format {
            b"mp4a" if !config.is_empty() => Some(("A_AAC", config.to_vec())),
            b"ac-3" => Some(("A_AC3", Vec::new())),
            b"ec-3" => Some(("A_EAC3", Vec::new())),
            _ => None,
        }
    }
}

/// Microseconds: every timestamp below counts in them.
const TIMESTAMP_SCALE: u64 = 1000;

/// How far apart, in the stream's bytes, the places a seek can land on are: one for each cue, far enough apart that
/// what follows a cue never reaches the next.
pub(super) const STRIDE: u64 = 1 << 40;

/// What makes a stream seekable: its length, and when each place a seek lands on starts, in microseconds.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Index {
    pub duration: u64,
    pub cues: Vec<u64>,
}

/// Where the clusters that follow cue `k` start, in the bytes of a stream whose header is `header` bytes long.
pub(super) fn cue_offset(header: u64, k: usize) -> u64 {
    header + k as u64 * STRIDE
}

fn vint_size(size: u64) -> Vec<u8> {
    let length = (1..=8).find(|&n| size < (1u64 << (7 * n)) - 1).unwrap_or(8);
    let mut out = vec![0; length];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = (size >> (8 * (length - 1 - i))) as u8;
    }
    out[0] |= 0x80 >> (length - 1);
    out
}

fn element(id: u32, body: &[u8]) -> Vec<u8> {
    let mut out = id_bytes(id);
    out.extend_from_slice(&vint_size(body.len() as u64));
    out.extend_from_slice(body);
    out
}

fn id_bytes(id: u32) -> Vec<u8> {
    let bytes = id.to_be_bytes();
    let skip = bytes.iter().position(|&b| b != 0).unwrap_or(3);
    bytes[skip..].to_vec()
}

fn uint(id: u32, value: u64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let skip = bytes.iter().position(|&b| b != 0).unwrap_or(7);
    element(id, &bytes[skip..])
}

fn float(id: u32, value: f64) -> Vec<u8> {
    element(id, &value.to_be_bytes())
}

fn text(id: u32, value: &str) -> Vec<u8> {
    element(id, value.as_bytes())
}

/// The EBML header, the segment's start, its tracks and, for a seekable stream, its duration and cues: cue `k`
/// points at `cue_offset(header length, k)`, its position written on 8 bytes so that the header's length does not
/// depend on it.
pub(super) fn header(tracks: &[Track], index: Option<&Index>) -> Vec<u8> {
    let ebml = [uint(0x4286, 1), uint(0x42F7, 1), uint(0x42F2, 4), uint(0x42F3, 8), text(0x4282, "matroska"), uint(0x4287, 4), uint(0x4285, 2)].concat();
    let mut info = [uint(0x2AD7B1, TIMESTAMP_SCALE), text(0x4D80, "nightglass"), text(0x5741, "nightglass")].concat();
    if let Some(index) = index {
        info.extend(float(0x4489, index.duration as f64));
    }
    let mut entries = Vec::new();
    for (i, track) in tracks.iter().enumerate() {
        let number = i as u64 + 1;
        let mut entry = [uint(0xD7, number), uint(0x73C5, number), uint(0x9C, 0)].concat();
        match track {
            Track::Video { width, height, format, colour } => {
                entry.extend([uint(0x83, 1), text(0x86, "V_UNCOMPRESSED"), uint(0x88, 1)].concat());
                let video = [uint(0xB0, (*width).into()), uint(0xBA, (*height).into()), element(0x2EB524, &fourcc(*format)), colour_of(*format, *colour)].concat();
                entry.extend(element(0xE0, &video));
            }
            Track::Audio { codec, private, channels, rate, language, name, default } => {
                entry.extend([uint(0x83, 2), text(0x86, codec), uint(0x88, u64::from(*default))].concat());
                if !private.is_empty() {
                    entry.extend(element(0x63A2, private));
                }
                if let Some(language) = language {
                    entry.extend(text(0x22B59C, language));
                }
                if let Some(name) = name {
                    entry.extend(text(0x536E, name));
                }
                entry.extend(element(0xE1, &[float(0xB5, f64::from(*rate)), uint(0x9F, (*channels).into())].concat()));
            }
        }
        entries.extend(element(0xAE, &entry));
    }
    let mut out = element(0x1A45DFA3, &ebml);
    out.extend_from_slice(&id_bytes(0x18538067));
    out.extend_from_slice(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    let data_start = out.len() as u64;
    out.extend(element(0x1549A966, &info));
    out.extend(element(0x1654AE6B, &entries));
    if let Some(index) = index {
        let cues = |positions: &dyn Fn(usize) -> u64| {
            let points = index.cues.iter().enumerate().map(|(k, time)| element(0xBB, &[uint(0xB3, *time), element(0xB7, &[uint(0xF7, 1), element(0xF1, &positions(k).to_be_bytes())].concat())].concat()));
            element(0x1C53BB6B, &points.collect::<Vec<_>>().concat())
        };
        let length = out.len() as u64 + cues(&|_| 0).len() as u64;
        out.extend(cues(&|k| cue_offset(length, k) - data_start));
    }
    out
}

/// The raw video tag FFmpeg, and so mpv, reads `format` by.
fn fourcc(format: PixelFormat) -> [u8; 4] {
    match (format.chroma, format.bits) {
        (Chroma::Yuv420, 8) => *b"I420",
        (Chroma::Yuv422, 8) => *b"Y42B",
        (Chroma::Yuv444, 8) => *b"444P",
        (chroma, bits) => {
            let layout = match chroma {
                Chroma::Yuv420 => 11,
                Chroma::Yuv422 => 10,
                Chroma::Yuv444 => 0,
            };
            [b'Y', b'3', layout, bits]
        }
    }
}

/// `Colour`: its bit depth, and what the stream says of its primaries, transfer, matrix and range.
fn colour_of(format: PixelFormat, colour: Colour) -> Vec<u8> {
    let mut body = vec![uint(0x55B2, format.bits.into())];
    if colour.matrix != 2 {
        body.push(uint(0x55B1, colour.matrix.into()));
    }
    if let Some(full) = colour.full_range {
        body.push(uint(0x55B9, if full { 2 } else { 1 }));
    }
    if colour.transfer != 2 {
        body.push(uint(0x55BA, colour.transfer.into()));
    }
    if colour.primaries != 2 {
        body.push(uint(0x55BB, colour.primaries.into()));
    }
    element(0x55B0, &body.concat())
}

/// One frame of `track` (from 1) at `timestamp` microseconds, as a cluster of its own.
pub(super) fn block(track: usize, timestamp: u64, data: &[u8]) -> Vec<u8> {
    let mut simple = vint_size(track as u64);
    simple.extend_from_slice(&[0, 0, 0x80]);
    let mut cluster = uint(0xE7, timestamp);
    cluster.extend_from_slice(&id_bytes(0xA3));
    cluster.extend_from_slice(&vint_size((simple.len() + data.len()) as u64));
    cluster.extend_from_slice(&simple);
    let mut out = id_bytes(0x1F43B675);
    out.extend_from_slice(&vint_size((cluster.len() + data.len()) as u64));
    out.extend_from_slice(&cluster);
    out.extend_from_slice(data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_take_the_fewest_bytes() {
        assert_eq!(vint_size(0), [0x80]);
        assert_eq!(vint_size(126), [0xFE]);
        assert_eq!(vint_size(127), [0x40, 0x7F], "all ones in one byte means unknown");
        assert_eq!(vint_size(3_110_400), [0x10, 0x2F, 0x76, 0x00]);
        assert_eq!(id_bytes(0x1A45DFA3), [0x1A, 0x45, 0xDF, 0xA3]);
        assert_eq!(id_bytes(0xA3), [0xA3]);
        assert_eq!(uint(0xD7, 0), [0xD7, 0x81, 0]);
    }

    #[test]
    fn blocks_stand_in_clusters_of_their_own() {
        let data = [9; 5];
        let out = block(2, 40_000, &data);
        let cluster_body = [&[0xE7, 0x82, 0x9C, 0x40][..], &[0xA3, 0x89, 0x82, 0, 0, 0x80], &data].concat();
        assert_eq!(out, [&[0x1F, 0x43, 0xB6, 0x75, 0x80 | cluster_body.len() as u8][..], &cluster_body].concat());
    }

    #[test]
    fn the_header_names_each_track() {
        let video = Track::Video { width: 1920, height: 1080, format: PixelFormat::I420, colour: Colour::default() };
        let audio = Track::Audio { codec: "A_AAC", private: vec![0x11, 0x90], channels: 2, rate: 48000, language: Some("fra".into()), name: None, default: true };
        let out = header(&[video, audio], None);
        assert!(out.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]));
        let find = |needle: &[u8]| out.windows(needle.len()).any(|w| w == needle);
        assert!(find(b"V_UNCOMPRESSED") && find(&[0x2E, 0xB5, 0x24, 0x84, b'I', b'4', b'2', b'0']));
        assert!(find(&[0x55, 0xB0, 0x84, 0x55, 0xB2, 0x81, 8]), "8 bits, nothing else said");
        assert!(find(&[0x63, 0xA2, 0x82, 0x11, 0x90]) && find(b"fra"));
        assert!(find(&[0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]), "a live segment, of unknown size");
    }

    #[test]
    fn deeper_pictures_name_their_layout_and_colour() {
        let hdr = Colour { primaries: 9, transfer: 16, matrix: 9, full_range: Some(false) };
        let video = Track::Video { width: 64, height: 48, format: PixelFormat { chroma: Chroma::Yuv420, bits: 10 }, colour: hdr };
        let out = header(&[video], None);
        let find = |needle: &[u8]| out.windows(needle.len()).any(|w| w == needle);
        assert!(find(&[0x2E, 0xB5, 0x24, 0x84, b'Y', b'3', 11, 10]));
        assert!(find(&[0x55, 0xB0, 0x94, 0x55, 0xB2, 0x81, 10, 0x55, 0xB1, 0x81, 9, 0x55, 0xB9, 0x81, 1, 0x55, 0xBA, 0x81, 16, 0x55, 0xBB, 0x81, 9]));
        assert_eq!(fourcc(PixelFormat { chroma: Chroma::Yuv444, bits: 12 }), [b'Y', b'3', 0, 12]);
        assert_eq!(&fourcc(PixelFormat { chroma: Chroma::Yuv422, bits: 8 }), b"Y42B");
    }

    #[test]
    fn cues_point_a_stride_apart_from_the_header_s_end() {
        let video = Track::Video { width: 16, height: 16, format: PixelFormat::I420, colour: Colour::default() };
        let index = Index { duration: 6_000_000, cues: vec![0, 2_000_000, 4_000_000] };
        let out = header(std::slice::from_ref(&video), Some(&index));
        let find = |needle: &[u8]| out.windows(needle.len()).position(|w| w == needle);
        assert!(find(&[0x44, 0x89, 0x88, 0x41, 0x56, 0xE3, 0x60, 0, 0, 0, 0]).is_some(), "6 s");
        let data_start = (find(&[0x18, 0x53, 0x80, 0x67]).unwrap() + 12) as u64;
        let cues = find(&[0x1C, 0x53, 0xBB, 0x6B]).unwrap();
        let positions: Vec<u64> = out[cues..].windows(2).enumerate().filter(|(_, w)| w == &[0xF1, 0x88]).map(|(i, _)| u64::from_be_bytes(out[cues + i + 2..cues + i + 10].try_into().unwrap())).collect();
        let length = out.len() as u64;
        assert_eq!(positions, (0..3).map(|k| cue_offset(length, k) - data_start).collect::<Vec<_>>());
        assert_eq!(cue_offset(length, 1) - cue_offset(length, 0), STRIDE);
        assert!(find(&[0xB3, 0x83, 0x1E, 0x84, 0x80]).is_some(), "the second cue at 2 s");
        assert_eq!(header(&[video], None).len() + 11, cues, "no duration, no cues without an index");
    }
}
