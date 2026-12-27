import { describe, expect, it } from 'vitest';
import { qualityLabel, trackName, videoQualities, type Track } from './tracks';

const video = (id: number, extra: Partial<Track>): Track => ({ id, type: 'video', selected: false, ...extra });

it('omits the internal Media3 cue type from subtitle names', () => {
  expect(trackName({ id: 1, type: 'sub', lang: 'fr', title: 'Français', codec: 'x-media3-cues', selected: true })).toBe('FR · Français');
});

it.each([
  ['mp4a-latm', 'AAC'],
  ['eac3', 'Dolby Digital Plus'],
  ['pcm_s16le', 'PCM'],
  ['X-SubRip', 'SRT'],
  ['opus', 'OPUS'],
])('names %s as viewers know it', (codec, name) => {
  expect(trackName({ id: 1, type: 'audio', codec, selected: true })).toBe(name);
});

it.each([
  [2, 'AC3'],
  [6, '5.1'],
  [8, '7.1'],
  [4, '4ch'],
])('names %i channels as a speaker layout where there is one', (count, end) => {
  expect(trackName({ id: 1, type: 'audio', title: 'AC3', selected: true, 'demux-channel-count': count }).split(' · ').pop()).toBe(end);
});

describe('quality', () => {
  it('labels a video track by its title, else its height, frame rate above 30 and codec', () => {
    expect(qualityLabel(video(1, { title: 'Full HD', 'demux-h': 1080, codec: 'vp9' }))).toBe('Full HD');
    expect(qualityLabel(video(1, { 'demux-h': 1080, 'demux-fps': 59.94, codec: 'vp9' }))).toBe('1080p60 VP9');
    expect(qualityLabel(video(1, { 'demux-h': 720, 'demux-fps': 29.97, codec: 'h264' }))).toBe('720p H264');
    expect(qualityLabel(video(1, { 'demux-h': 480 }))).toBe('480p');
    expect(qualityLabel(video(1, { codec: 'av1' }))).toBe('AV1');
    expect(qualityLabel(video(1, { 'demux-h': 1080, codec: 'avc' }))).toBe('1080p H264');
    expect(qualityLabel(video(1, {}))).toBe('');
    expect(qualityLabel(video(1, { 'demux-h': 720, codec: 'h264', 'hls-bitrate': 2_495_000 }))).toBe('720p H264 2.5 Mb/s');
  });

  it('lists the video tracks highest first, without cover art', () => {
    const tracks: Track[] = [
      video(1, { 'demux-h': 720 }),
      { id: 1, type: 'audio', selected: true },
      video(2, { 'demux-h': 1080, 'demux-fps': 30 }),
      video(3, { 'demux-h': 1080, 'demux-fps': 60 }),
      video(4, { image: true }),
      video(5, {}),
    ];
    expect(videoQualities(tracks).map((t) => t.id)).toEqual([3, 2, 1, 5]);
  });

  it('puts the richer of two HLS variants of the same height first', () => {
    const tracks = [video(1, { 'demux-h': 720, 'hls-bitrate': 1_200_000 }), video(2, { 'demux-h': 720, 'hls-bitrate': 2_500_000 })];
    expect(videoQualities(tracks).map((t) => t.id)).toEqual([2, 1]);
  });
});
