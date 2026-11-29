//! Video the CDM only releases as decoded pictures: what its decoder needs, and what comes out of it.

use crate::mp4::Media;
use crate::protocol::{Codec, Sample, Scheme};
use crate::{BoxFuture, DrmError, Result};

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
        Ok(VideoConfig { codec, profile, width: media.width.into(), height: media.height.into(), scheme, record: media.config.clone() })
    }

    /// Room for one picture, whatever size the decoder settles on near the announced one.
    pub fn picture_room(&self) -> usize {
        let (w, h) = (self.width.max(16) as usize + 64, self.height.max(16) as usize + 64);
        w * h * 3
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

/// A decoded picture: planar 4:2:0 with 8 bits a sample, Y then U then V, each row as wide as the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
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
}
