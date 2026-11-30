//! Video the CDM only releases as decoded pictures: what its decoder needs, and what comes out of it.

use serde::{Deserialize, Serialize};

use crate::mp4::{Colour, Media};
use crate::protocol::{Codec, Sample, Scheme};
use crate::{BoxFuture, DrmError, Result};

/// How the chroma planes are subsampled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Chroma {
    #[serde(rename = "420")]
    Yuv420,
    #[serde(rename = "422")]
    Yuv422,
    #[serde(rename = "444")]
    Yuv444,
}

/// Planar YUV, Y then U then V, each row as wide as its plane: one byte a sample at 8 bits, two little-endian bytes
/// above.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelFormat {
    pub chroma: Chroma,
    pub bits: u8,
}

impl PixelFormat {
    pub const I420: PixelFormat = PixelFormat { chroma: Chroma::Yuv420, bits: 8 };

    pub fn sample_bytes(&self) -> usize {
        if self.bits > 8 { 2 } else { 1 }
    }

    /// Width and height in samples of each plane of a `width` by `height` picture.
    pub fn planes(&self, width: usize, height: usize) -> [(usize, usize); 3] {
        let chroma = match self.chroma {
            Chroma::Yuv420 => (width.div_ceil(2), height.div_ceil(2)),
            Chroma::Yuv422 => (width.div_ceil(2), height),
            Chroma::Yuv444 => (width, height),
        };
        [(width, height), chroma, chroma]
    }

    /// Bytes of a `width` by `height` picture.
    pub fn size(&self, width: usize, height: usize) -> usize {
        self.planes(width, height).iter().map(|(w, h)| w * h).sum::<usize>() * self.sample_bytes()
    }
}

impl std::fmt::Display for PixelFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let chroma = match self.chroma {
            Chroma::Yuv420 => "4:2:0",
            Chroma::Yuv422 => "4:2:2",
            Chroma::Yuv444 => "4:4:4",
        };
        write!(f, "{}-bit {chroma}", self.bits)
    }
}

/// A video stream as the CDM's decoder takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoConfig {
    pub codec: Codec,
    /// The configuration record's own profile.
    pub profile: u8,
    pub width: u32,
    pub height: u32,
    pub scheme: Option<Scheme>,
    /// The body of `avcC`, `vpcC` or `av1C`.
    pub record: Vec<u8>,
    /// What its pictures come out as.
    pub format: PixelFormat,
    pub colour: Colour,
}

impl VideoConfig {
    /// The decoder configuration of a video sample entry, encrypted with `scheme`.
    pub fn of(media: &Media, scheme: Option<Scheme>) -> Result<VideoConfig> {
        let (codec, profile) = match &media.format {
            b"avc1" | b"avc3" => (Codec::H264, media.config.get(1).copied()),
            b"vp09" => (Codec::Vp9, media.config.get(4).copied()),
            b"av01" => (Codec::Av1, media.config.get(1).map(|b| b >> 5)),
            other => return Err(DrmError::Unsupported(format!("{} video in Widevine's decoder", String::from_utf8_lossy(other).trim()))),
        };
        let profile = profile.ok_or_else(|| DrmError::Malformed(format!("{codec:?} without its configuration record")))?;
        let record = &media.config;
        let (format, colour) = match codec {
            Codec::H264 => match Sps::of_record(record) {
                Some(sps) => (sps.format, sps.colour),
                None => (PixelFormat { chroma: Chroma::Yuv420, bits: if profile == 110 { 10 } else { 8 } }, Colour::default()),
            },
            Codec::Vp9 => vp9(record, profile),
            Codec::Av1 => (av1(record), Colour::default()),
        };
        let colour = media.colour.unwrap_or(colour);
        Ok(VideoConfig { codec, profile, width: media.width.into(), height: media.height.into(), scheme, record: record.clone(), format, colour })
    }

    /// An error naming what the CDM's decoder can't decode: Google's desktop CDM decodes 4:2:0 only, H.264 in 8 bits
    /// only, and no HEVC at all.
    pub fn decodable(&self) -> Result<()> {
        let refused = match (self.codec, self.format) {
            (_, PixelFormat { chroma: Chroma::Yuv420, bits: 8 }) => false,
            (Codec::H264, _) => true,
            (_, PixelFormat { chroma, bits }) => chroma != Chroma::Yuv420 || !matches!(bits, 10 | 12),
        };
        match refused {
            false => Ok(()),
            true => Err(DrmError::Unsupported(format!("{:?} profile {} video in {}, which Widevine's decoder doesn't decode", self.codec, self.profile, self.format))),
        }
    }

    /// Room for one picture, whatever size and format the decoder settles on near the announced ones.
    pub fn picture_room(&self) -> usize {
        let (w, h) = (self.width.max(16) as usize + 64, self.height.max(16) as usize + 64);
        w * h * 6
    }
}

/// `vpcC` version 1: bit depth, subsampling and colour; the profile alone otherwise.
fn vp9(record: &[u8], profile: u8) -> (PixelFormat, Colour) {
    match record {
        [1, _, _, _, _, _, packed, primaries, transfer, matrix, ..] => {
            let chroma = match (packed >> 1) & 7 {
                0 | 1 => Chroma::Yuv420,
                2 => Chroma::Yuv422,
                _ => Chroma::Yuv444,
            };
            (PixelFormat { chroma, bits: packed >> 4 }, Colour { primaries: *primaries, transfer: *transfer, matrix: *matrix, full_range: Some(packed & 1 != 0) })
        }
        _ => {
            let chroma = if profile & 1 == 0 { Chroma::Yuv420 } else { Chroma::Yuv444 };
            (PixelFormat { chroma, bits: if profile >= 2 { 10 } else { 8 } }, Colour::default())
        }
    }
}

/// `av1C`: bit depth and subsampling.
fn av1(record: &[u8]) -> PixelFormat {
    let Some(&packed) = record.get(2) else { return PixelFormat::I420 };
    let bits = match (packed & 0x40 != 0, packed & 0x20 != 0) {
        (false, _) => 8,
        (true, false) => 10,
        (true, true) => 12,
    };
    let chroma = match (packed & 0x08 != 0, packed & 0x04 != 0) {
        (true, true) => Chroma::Yuv420,
        (true, false) => Chroma::Yuv422,
        (false, _) => Chroma::Yuv444,
    };
    let chroma = if packed & 0x10 != 0 { Chroma::Yuv420 } else { chroma };
    PixelFormat { chroma, bits }
}

/// An H.264 sequence parameter set (ITU-T H.264 7.3.2.1.1), as far as its format and colour.
struct Sps {
    format: PixelFormat,
    colour: Colour,
}

struct Bits {
    data: Vec<u8>,
    at: usize,
}

impl Bits {
    /// A NAL unit's payload, emulation prevention bytes taken out.
    fn of_nal(nal: &[u8]) -> Bits {
        let mut data = Vec::with_capacity(nal.len());
        let mut zeros = 0;
        for &byte in nal.iter().skip(1) {
            if zeros >= 2 && byte == 3 {
                zeros = 0;
                continue;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            data.push(byte);
        }
        Bits { data, at: 0 }
    }

    fn bit(&mut self) -> Option<u32> {
        let byte = self.data.get(self.at / 8)?;
        let bit = (byte >> (7 - self.at % 8)) & 1;
        self.at += 1;
        Some(u32::from(bit))
    }

    fn bits(&mut self, n: u32) -> Option<u32> {
        (0..n).try_fold(0, |v, _| Some((v << 1) | self.bit()?))
    }

    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1u32 << zeros) - 1 + self.bits(zeros)?)
    }

    fn se(&mut self) -> Option<i32> {
        let v = self.ue()?;
        Some(if v % 2 == 1 { v.div_ceil(2) as i32 } else { -((v / 2) as i32) })
    }
}

impl Sps {
    /// The first SPS of an `avcC` body.
    fn of_record(record: &[u8]) -> Option<Sps> {
        if record.get(5)? & 0x1f == 0 {
            return None;
        }
        let size = usize::from(u16::from_be_bytes(record.get(6..8)?.try_into().ok()?));
        Sps::parse(record.get(8..8 + size)?)
    }

    fn parse(nal: &[u8]) -> Option<Sps> {
        let mut b = Bits::of_nal(nal);
        let profile = b.bits(8)?;
        b.bits(16)?;
        b.ue()?;
        let (mut chroma, mut bits) = (Chroma::Yuv420, 8);
        if matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135) {
            let format = b.ue()?;
            if format == 3 {
                b.bit()?;
            }
            chroma = match format {
                2 => Chroma::Yuv422,
                3 => Chroma::Yuv444,
                _ => Chroma::Yuv420,
            };
            bits = 8 + b.ue()?.min(8) as u8;
            b.ue()?;
            b.bit()?;
            if b.bit()? == 1 {
                for i in 0..if format == 3 { 12 } else { 8 } {
                    if b.bit()? == 1 {
                        let (mut last, mut next) = (8i32, 8i32);
                        for _ in 0..if i < 6 { 16 } else { 64 } {
                            if next != 0 {
                                next = (i64::from(last) + i64::from(b.se()?)).rem_euclid(256) as i32;
                            }
                            last = if next == 0 { last } else { next };
                        }
                    }
                }
            }
        }
        let format = PixelFormat { chroma, bits };
        b.ue()?;
        match b.ue()? {
            0 => {
                b.ue()?;
            }
            1 => {
                b.bit()?;
                b.se()?;
                b.se()?;
                for _ in 0..b.ue()? {
                    b.se()?;
                }
            }
            _ => {}
        }
        b.ue()?;
        b.bit()?;
        b.ue()?;
        b.ue()?;
        if b.bit()? == 0 {
            b.bit()?;
        }
        b.bit()?;
        if b.bit()? == 1 {
            for _ in 0..4 {
                b.ue()?;
            }
        }
        let mut colour = Colour::default();
        if b.bit() == Some(1) {
            let read = |b: &mut Bits, colour: &mut Colour| -> Option<()> {
                if b.bit()? == 1 && b.bits(8)? == 255 {
                    b.bits(32)?;
                }
                if b.bit()? == 1 {
                    b.bit()?;
                }
                if b.bit()? == 1 {
                    b.bits(3)?;
                    colour.full_range = Some(b.bit()? == 1);
                    if b.bit()? == 1 {
                        (colour.primaries, colour.transfer, colour.matrix) = (b.bits(8)? as u8, b.bits(8)? as u8, b.bits(8)? as u8);
                    }
                }
                Some(())
            };
            read(&mut b, &mut colour);
        }
        Some(Sps { format, colour })
    }
}

/// H.264 as the CDM's decoder takes it, the way Chromium hands it over: a start code in front of each NAL unit
/// rather than its length, and the parameter sets in front of each keyframe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnexB {
    parameter_sets: Vec<u8>,
}

const START: [u8; 4] = [0, 0, 0, 1];

impl AnnexB {
    /// From the body of `avcC`. Only 4-byte NAL lengths are taken: a start code then fits in place of each.
    pub fn of(record: &[u8]) -> Result<AnnexB> {
        let malformed = || DrmError::Malformed("avcC shorter than its parameter sets".into());
        let length_size = usize::from(record.get(4).ok_or_else(malformed)? & 3) + 1;
        if length_size != 4 {
            return Err(DrmError::Unsupported(format!("H.264 with {length_size}-byte NAL lengths")));
        }
        let mut parameter_sets = Vec::new();
        let mut at = 5;
        for mask in [0x1f, 0xff] {
            let count = record.get(at).ok_or_else(malformed)? & mask;
            at += 1;
            for _ in 0..count {
                let size = usize::from(u16::from_be_bytes(record.get(at..at + 2).ok_or_else(malformed)?.try_into().expect("2 bytes")));
                parameter_sets.extend_from_slice(&START);
                parameter_sets.extend_from_slice(record.get(at + 2..at + 2 + size).ok_or_else(malformed)?);
                at += 2 + size;
            }
        }
        Ok(AnnexB { parameter_sets })
    }

    /// `data`, one sample, with start codes, and the parameter sets first for a keyframe. Its `subsamples` count
    /// the bytes put in front as clear.
    pub fn convert(&self, data: &[u8], keyframe: bool, sample: Option<&mut Sample>) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(data.len() + self.parameter_sets.len());
        if keyframe {
            out.extend_from_slice(&self.parameter_sets);
        }
        let start = out.len();
        out.extend_from_slice(data);
        let mut at = start;
        while at < out.len() {
            let Some(length) = out.get(at..at + 4).map(|l| u32::from_be_bytes(l.try_into().expect("4 bytes")) as usize) else {
                return Err(DrmError::Malformed("H.264 sample cut inside a NAL length".into()));
            };
            out[at..at + 4].copy_from_slice(&START);
            at += 4 + length;
        }
        if at != out.len() {
            return Err(DrmError::Malformed("H.264 NAL unit longer than its sample".into()));
        }
        if let Some(sample) = sample.filter(|_| start > 0) {
            sample.size += start as u32;
            match sample.subsamples.first_mut() {
                Some((clear, _)) => *clear += start as u32,
                None => sample.subsamples = vec![(start as u32, data.len() as u32)],
            }
        }
        Ok(out)
    }
}

/// A decoded picture, laid out as `format` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    /// The timestamp its sample went in with.
    pub timestamp: i64,
    pub data: Vec<u8>,
}

/// The CDM's decoder for one video stream. Samples go in decode order; pictures come out in presentation order.
pub trait VideoDecoder: Send {
    /// `data` is one whole sample, protected as `sample` says (none when clear); no data drains the decoder. The
    /// picture it gives back, if any yet.
    fn decode(&mut self, sample: Option<Sample>, data: Vec<u8>, timestamp: i64) -> BoxFuture<'_, Result<Option<Frame>>>;

    /// Drops what the decoder holds, before samples that don't follow the last.
    fn reset(&mut self) -> BoxFuture<'_, Result<()>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h264_samples_get_start_codes_and_keyframes_their_parameter_sets() {
        let record = [1, 100, 0, 40, 0xff, 0xe1, 0, 2, 0x67, 1, 1, 0, 1, 0x68];
        let annex_b = AnnexB::of(&record).unwrap();
        let data = [0, 0, 0, 2, 0x65, 9, 0, 0, 0, 1, 0x06];
        let mut sample = Sample { size: 11, scheme: Scheme::Cenc, kid: vec![1; 16], iv: vec![0; 16], pattern: None, subsamples: vec![(6, 5)] };
        let out = annex_b.convert(&data, true, Some(&mut sample)).unwrap();
        assert_eq!(out, [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 0, 0, 0, 1, 0x65, 9, 0, 0, 0, 1, 0x06]);
        assert_eq!((sample.size, sample.subsamples), (22, vec![(17, 5)]));
        assert_eq!(annex_b.convert(&data, false, None).unwrap(), [0, 0, 0, 1, 0x65, 9, 0, 0, 0, 1, 0x06]);
        assert!(annex_b.convert(&[0, 0, 0, 9, 1], false, None).is_err(), "a NAL unit longer than the sample");
        assert!(matches!(AnnexB::of(&[1, 100, 0, 40, 0xfd, 0xe0, 0]), Err(DrmError::Unsupported(_))), "2-byte lengths");
    }

    #[test]
    fn sample_entries_name_their_decoder() {
        let media = Media { format: *b"avc1", width: 1920, height: 1080, config: vec![1, 100, 0, 40], ..Media::default() };
        let config = VideoConfig::of(&media, Some(Scheme::Cenc)).unwrap();
        assert_eq!((config.codec, config.profile, config.width, config.height, config.scheme), (Codec::H264, 100, 1920, 1080, Some(Scheme::Cenc)));
        let vp9 = Media { format: *b"vp09", config: vec![1, 0, 0, 0, 2, 10], ..Media::default() };
        assert_eq!(VideoConfig::of(&vp9, None).unwrap().profile, 2);
        let av1 = Media { format: *b"av01", config: vec![0x81, 0x20], ..Media::default() };
        assert_eq!(VideoConfig::of(&av1, None).unwrap().profile, 1);
        let hevc = Media { format: *b"hvc1", config: vec![1], ..Media::default() };
        assert!(matches!(VideoConfig::of(&hevc, None), Err(DrmError::Unsupported(_))));
    }

    /// x264 High 10, BT.2020 matrix, full range, primaries and transfer unspecified, as FFmpeg 9.0.2 writes its `avcC`.
    const HIGH10: [u8; 49] = [
        0x01, 0x6e, 0x00, 0x0a, 0xff, 0xe1, 0x00, 0x1c, 0x67, 0x6e, 0x00, 0x0a, 0xa6, 0xcd, 0x94, 0x47, 0xb0, 0x16, 0xe0, 0x40, 0x41, 0x28, 0x00, 0x00, 0x03, 0x00, 0x08, 0x00, 0x00, 0x03, 0x01,
        0x90, 0x78, 0x91, 0x2c, 0xb0, 0x01, 0x00, 0x06, 0x68, 0xeb, 0xe3, 0xcb, 0x22, 0xc0, 0xfd, 0xfa, 0xfa, 0x00,
    ];

    #[test]
    fn h264_takes_its_format_and_colour_from_its_sequence_parameter_set() {
        let media = Media { format: *b"avc1", width: 64, height: 48, config: HIGH10.to_vec(), ..Media::default() };
        let config = VideoConfig::of(&media, None).unwrap();
        assert_eq!(config.format, PixelFormat { chroma: Chroma::Yuv420, bits: 10 });
        assert_eq!(config.colour, Colour { primaries: 2, transfer: 2, matrix: 9, full_range: Some(true) });
        assert_eq!(config.decodable().unwrap_err().to_string(), DrmError::Unsupported("H264 profile 110 video in 10-bit 4:2:0, which Widevine's decoder doesn't decode".into()).to_string());
        let colr = Colour { primaries: 1, transfer: 1, matrix: 1, full_range: Some(false) };
        assert_eq!(VideoConfig::of(&Media { colour: Some(colr), ..media }, None).unwrap().colour, colr, "colr comes first");
        let baseline = Media { format: *b"avc1", config: vec![1, 66, 0, 30, 0xff, 0xe0, 0], ..Media::default() };
        let config = VideoConfig::of(&baseline, None).unwrap();
        assert_eq!((config.format, config.colour), (PixelFormat::I420, Colour::default()), "no SPS: 8-bit 4:2:0, colour unspecified");
        assert!(config.decodable().is_ok());
    }

    #[test]
    fn vp9_and_av1_take_their_format_from_their_records() {
        let vp9 = Media { format: *b"vp09", config: vec![1, 0, 0, 0, 2, 10, 0xa1, 9, 16, 9, 0, 0], ..Media::default() };
        let config = VideoConfig::of(&vp9, None).unwrap();
        assert_eq!((config.format, config.colour), (PixelFormat { chroma: Chroma::Yuv420, bits: 10 }, Colour { primaries: 9, transfer: 16, matrix: 9, full_range: Some(true) }));
        assert!(config.decodable().is_ok(), "VP9 profile 2");
        let vp9_444 = Media { format: *b"vp09", config: vec![1, 0, 0, 0, 1, 10, 0x86, 1, 1, 1, 0, 0], ..Media::default() };
        assert!(matches!(VideoConfig::of(&vp9_444, None).unwrap().decodable(), Err(DrmError::Unsupported(_))), "VP9 profile 1");
        let av1_10 = Media { format: *b"av01", config: vec![0x81, 0x00, 0x4c, 0], ..Media::default() };
        let config = VideoConfig::of(&av1_10, None).unwrap();
        assert_eq!(config.format, PixelFormat { chroma: Chroma::Yuv420, bits: 10 });
        assert!(config.decodable().is_ok());
        let av1_444 = Media { format: *b"av01", config: vec![0x81, 0x20, 0x00, 0], ..Media::default() };
        assert_eq!(VideoConfig::of(&av1_444, None).unwrap().format, PixelFormat { chroma: Chroma::Yuv444, bits: 8 });
    }

    #[test]
    fn pixel_formats_size_their_planes() {
        assert_eq!(PixelFormat::I420.size(5, 3), 15 + 2 * 3 * 2);
        assert_eq!(PixelFormat { chroma: Chroma::Yuv420, bits: 10 }.size(4, 2), 2 * (8 + 2 * 2));
        assert_eq!(PixelFormat { chroma: Chroma::Yuv422, bits: 12 }.planes(5, 3), [(5, 3), (3, 3), (3, 3)]);
        assert_eq!(PixelFormat { chroma: Chroma::Yuv444, bits: 9 }.size(2, 2), 24);
        assert_eq!(PixelFormat { chroma: Chroma::Yuv422, bits: 10 }.to_string(), "10-bit 4:2:2");
    }
}
