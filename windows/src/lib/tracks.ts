/** One entry of mpv's `track-list`. */
export interface Track {
  id: number;
  type: 'video' | 'audio' | 'sub';
  lang?: string;
  title?: string;
  codec?: string;
  selected: boolean;
  'demux-channel-count'?: number;
  'demux-h'?: number;
  'demux-fps'?: number;
  /** The variant's bitrate in an HLS master playlist. */
  'hls-bitrate'?: number;
  /** Cover art, not a video. */
  image?: boolean;
}

/** The formats mpv and Media3 name after their own internals, as viewers know them. */
const FORMATS: Record<string, string> = {
  'mp4a-latm': 'AAC',
  mpeg: 'MP3',
  'mpeg-l2': 'MP2',
  ac3: 'Dolby Digital',
  eac3: 'Dolby Digital Plus',
  'eac3-joc': 'Dolby Atmos',
  ac4: 'Dolby AC-4',
  truehd: 'Dolby TrueHD',
  'true-hd': 'Dolby TrueHD',
  'vnd.dts': 'DTS',
  'vnd.dts.hd': 'DTS-HD',
  raw: 'PCM',
  avc: 'H264',
  'x-vnd.on2.vp8': 'VP8',
  'x-vnd.on2.vp9': 'VP9',
  av01: 'AV1',
  mpeg2: 'MPEG-2',
  mpeg2video: 'MPEG-2',
  'dolby-vision': 'Dolby Vision',
  subrip: 'SRT',
  'x-subrip': 'SRT',
  webvtt: 'VTT',
  'x-ssa': 'SSA',
  mov_text: 'Text',
  'x-quicktime-tx3g': 'Text',
  'ttml+xml': 'TTML',
  hdmv_pgs_subtitle: 'PGS',
  dvb_subtitle: 'DVB',
  dvbsubs: 'DVB',
  eia_608: 'CC',
  'cea-608': 'CC',
  'cea-708': 'CC',
};

const SPEAKERS: Record<number, string> = { 6: '5.1', 8: '7.1' };

/** Media3's internal representation of decoded cues says nothing about the source format. */
function format(codec: string | undefined): string | undefined {
  if (!codec || codec === 'x-media3-cues') return undefined;
  return FORMATS[codec.toLowerCase()] ?? (codec.toLowerCase().startsWith('pcm_') ? 'PCM' : codec.toUpperCase());
}

export function trackName(track: Track): string {
  const channels = track['demux-channel-count'] ?? 0;
  return [track.lang?.toUpperCase(), track.title, format(track.codec), channels > 2 ? (SPEAKERS[channels] ?? `${channels}ch`) : undefined]
    .filter(Boolean)
    .join(' · ');
}

/** "1080p60 VP9": the track's title, else its height, its frame rate when above 30, its codec, and an HLS variant's bitrate. */
export function qualityLabel(track: Track): string {
  if (track.title) return track.title;
  const height = track['demux-h'];
  const fps = track['demux-fps'] ?? 0;
  const bitrate = track['hls-bitrate'];
  return [height ? `${height}p${fps > 30 ? Math.round(fps) : ''}` : undefined, format(track.codec), bitrate ? `${(bitrate / 1e6).toFixed(1)} Mb/s` : undefined]
    .filter(Boolean)
    .join(' ');
}

/** The video tracks to choose between, highest first. */
export function videoQualities(tracks: Track[]): Track[] {
  return tracks
    .filter((t) => t.type === 'video' && !t.image)
    .sort(
      (a, b) =>
        (b['demux-h'] ?? 0) - (a['demux-h'] ?? 0) || (b['demux-fps'] ?? 0) - (a['demux-fps'] ?? 0) || (b['hls-bitrate'] ?? 0) - (a['hls-bitrate'] ?? 0),
    );
}
