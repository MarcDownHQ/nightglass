//! Google's CDM loaded in the helper, as far as a licence request: set `NIGHTGLASS_WIDEVINE_CDM` to a
//! `libwidevinecdm` file to run it. Nothing is ever sent to a licence server.

use nightglass_drm::client::{Backend, Helper};
use nightglass_drm::protocol::Key;

fn widevine_pssh(kid: [u8; 16]) -> Vec<u8> {
    let mut data = vec![0x12, 16];
    data.extend_from_slice(&kid);
    data.extend_from_slice(&[0x22, 10]);
    data.extend_from_slice(b"nightglass");
    let mut pssh = Vec::new();
    pssh.extend_from_slice(&(32 + data.len() as u32).to_be_bytes());
    pssh.extend_from_slice(b"pssh");
    pssh.extend_from_slice(&[0; 4]);
    pssh.extend_from_slice(&[0xed, 0xef, 0x8b, 0xa9, 0x79, 0xd6, 0x4a, 0xce, 0xa3, 0xc8, 0x27, 0xdc, 0xd5, 0x1d, 0x21, 0xed]);
    pssh.extend_from_slice(&(data.len() as u32).to_be_bytes());
    pssh.extend_from_slice(&data);
    pssh
}

#[tokio::test]
async fn google_cdm_issues_a_licence_request() {
    let Some(cdm) = std::env::var_os("NIGHTGLASS_WIDEVINE_CDM") else {
        eprintln!("NIGHTGLASS_WIDEVINE_CDM unset: skipped");
        return;
    };
    let helper = Helper::start(&Backend::native(env!("CARGO_BIN_EXE_nightglass-cdm"), cdm)).await.unwrap();
    assert!(helper.cdm_version().starts_with('4'), "{}", helper.cdm_version());
    helper.initialize().await.unwrap();
    let kid = *b"nightglass-test!";
    let session = helper.create_session(widevine_pssh(kid)).await.unwrap();
    assert!(!session.is_empty());
    let (_, challenge) = helper.next_message(&session).await.unwrap();
    assert!(challenge.len() > 64, "a signed licence request, {} bytes", challenge.len());
    assert_eq!(challenge[0], 0x08, "SignedMessage.type comes first");
    assert!(helper.keys().iter().all(|k| !k.usable()));
    let refused = helper.probe(&kid, false, nightglass_drm::protocol::Scheme::Cenc).await.unwrap_err();
    assert!(matches!(refused, nightglass_drm::DrmError::NoKey { .. }), "{refused}");
    let garbage = helper.update_session(&session, vec![0x08, 0x02, 0x12, 0x00]).await;
    assert!(matches!(garbage, Err(nightglass_drm::DrmError::Rejected(_))), "{garbage:?}");
    helper.close_session(&session).await.unwrap();
    let _: Vec<Key> = helper.keys();
}

/// Three clear H.264 frames (FFmpeg's test pattern, 64×48, x264 baseline) through Google's decoder, as a stream's
/// clear lead goes.
#[tokio::test]
async fn google_cdm_decodes_clear_h264() {
    use nightglass_drm::decode::{AnnexB, VideoConfig};
    use nightglass_drm::mp4::{Init, Segment};
    let Some(cdm) = std::env::var_os("NIGHTGLASS_WIDEVINE_CDM") else {
        eprintln!("NIGHTGLASS_WIDEVINE_CDM unset: skipped");
        return;
    };
    let file = include_bytes!("data/testsrc-64x48.mp4");
    let init = Init::parse(file).unwrap();
    let media = init.tracks[0].media.clone().unwrap();
    let segment = Segment::parse(file, &init, 0).unwrap();
    let helper = Helper::start(&Backend::native(env!("CARGO_BIN_EXE_nightglass-cdm"), cdm)).await.unwrap();
    helper.initialize().await.unwrap();
    let annex_b = AnnexB::of(&media.config).unwrap();
    let mut decoder = helper.open_decoder(VideoConfig::of(&media, None).unwrap()).await.unwrap();
    let mut pictures = Vec::new();
    for (i, sample) in segment.samples.iter().enumerate() {
        let data = annex_b.convert(&file[sample.offset..sample.offset + sample.size], sample.sync, None).unwrap();
        pictures.extend(decoder.decode(None, data, 40_000 * i as i64).await.unwrap());
    }
    while let Some(picture) = decoder.decode(None, Vec::new(), 0).await.unwrap() {
        pictures.push(picture);
    }
    assert_eq!(pictures.iter().map(|p| (p.width, p.height, p.timestamp, p.data.len())).collect::<Vec<_>>(), (0..3).map(|i| (64, 48, 40_000 * i, 64 * 48 * 3 / 2)).collect::<Vec<_>>());
    assert!(pictures[0].data[..64 * 48].iter().any(|&y| y > 128) && pictures[0].data[..64 * 48].iter().any(|&y| y < 64), "a test pattern, not a blank picture");
}

/// Every picture of a clear fMP4 file through Google's decoder, drained at the end.
async fn decode_file(cdm: &std::ffi::OsStr, file: &[u8]) -> (nightglass_drm::decode::VideoConfig, Vec<nightglass_drm::Result<Option<nightglass_drm::decode::Frame>>>) {
    use nightglass_drm::decode::{AnnexB, VideoConfig};
    use nightglass_drm::mp4::{Init, Segment};
    use nightglass_drm::protocol::Codec;
    let init = Init::parse(file).unwrap();
    let media = init.tracks[0].media.clone().unwrap();
    let config = VideoConfig::of(&media, None).unwrap();
    let segment = Segment::parse(file, &init, 0).unwrap();
    let helper = Helper::start(&Backend::native(env!("CARGO_BIN_EXE_nightglass-cdm"), cdm)).await.unwrap();
    helper.initialize().await.unwrap();
    let annex_b = (config.codec == Codec::H264).then(|| AnnexB::of(&media.config).unwrap());
    let mut decoder = helper.open_decoder(config.clone()).await.unwrap();
    let mut out = Vec::new();
    for (i, sample) in segment.samples.iter().enumerate() {
        let raw = &file[sample.offset..sample.offset + sample.size];
        let data = annex_b.as_ref().map_or_else(|| raw.to_vec(), |a| a.convert(raw, sample.sync, None).unwrap());
        out.push(decoder.decode(None, data, 40_000 * i as i64).await);
    }
    for _ in 0..segment.samples.len() {
        out.push(decoder.decode(None, Vec::new(), 0).await);
    }
    (config, out)
}

/// 10-bit 4:2:0 comes out of Google's decoder for VP9 profile 2 and AV1 Main, two bytes a sample; H.264 High 10 does
/// not, which is why the relay refuses it before trying.
#[tokio::test]
async fn google_cdm_decodes_ten_bit_vp9_and_av1_but_not_h264() {
    use nightglass_drm::decode::{Chroma, PixelFormat};
    let Some(cdm) = std::env::var_os("NIGHTGLASS_WIDEVINE_CDM") else {
        eprintln!("NIGHTGLASS_WIDEVINE_CDM unset: skipped");
        return;
    };
    let ten = PixelFormat { chroma: Chroma::Yuv420, bits: 10 };
    for file in [&include_bytes!("data/vp9-profile2-64x48.mp4")[..], &include_bytes!("data/av1-main10-64x48.mp4")[..]] {
        let (config, out) = decode_file(&cdm, file).await;
        assert_eq!(config.format, ten);
        config.decodable().unwrap();
        let pictures: Vec<_> = out.into_iter().filter_map(Result::unwrap).collect();
        assert_eq!(pictures.iter().map(|p| (p.width, p.height, p.format, p.data.len())).collect::<Vec<_>>(), vec![(64, 48, ten, 64 * 48 * 3); 3], "{:?}", config.codec);
        let luma: Vec<u16> = pictures[0].data[..64 * 48 * 2].chunks(2).map(|s| u16::from_le_bytes([s[0], s[1]])).collect();
        assert!(luma.iter().all(|&y| y < 1024) && luma.iter().any(|&y| y > 512) && luma.iter().any(|&y| y < 256), "10-bit samples of a test pattern");
    }
    let (config, out) = decode_file(&cdm, include_bytes!("data/h264-high10-64x48.mp4")).await;
    assert!(config.decodable().is_err());
    assert!(out.iter().all(|o| !matches!(o, Ok(Some(_)))), "no picture from H.264 High 10");
}
