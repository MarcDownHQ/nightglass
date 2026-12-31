import { isCaption } from './subtitles';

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

type Named = Pick<Track, 'id' | 'lang' | 'title'>;

/** The audio and subtitles picked together for a film or series. A side left out was not known: it asks for nothing. */
export interface TrackPair {
  audio?: Named;
  sub?: Named | 'off';
}

/** "fre", "fra" and "fr" are one language; undefined when the file does not say. */
function language(lang?: string): string | undefined {
  if (!lang || lang === 'und') return undefined;
  try {
    return Intl.getCanonicalLocales(lang)[0];
  } catch {
    return lang;
  }
}

/** The number alone can be another language in the next file. */
function named(track?: Track): Named | undefined {
  return track && (language(track.lang) || track.title) ? { id: track.id, lang: track.lang, title: track.title } : undefined;
}

const nativeSubs = (tracks: Track[]) => tracks.filter((t) => t.type === 'sub' && !isCaption(t));

/** What picking track `id` makes the pair, undefined with online subtitles or closed captions: other files may not have them. */
export function pickedPair(tracks: Track[], type: 'audio' | 'sub', id: number | 'no'): TrackPair | undefined {
  const shown = (kind: 'audio' | 'sub') => tracks.find((t) => t.type === kind && (kind === type ? t.id === id : t.selected));
  const sub = shown('sub');
  if (sub && (sub.id < 0 || isCaption(sub))) return undefined;
  return { audio: named(shown('audio')), sub: sub ? named(sub) : nativeSubs(tracks).length ? 'off' : undefined };
}

/** The track of the same language, then the same title, then the same number: full and forced subtitles can differ by that alone. */
function matching(tracks: Track[], want: Named): Track | undefined {
  const lang = language(want.lang);
  const same = tracks.filter((t) => language(t.lang) === lang);
  const titled = same.filter((t) => t.title === want.title);
  const among = titled.length || !lang ? titled : same;
  return among.find((t) => t.id === want.id) ?? among.find((t) => t.selected) ?? among[0];
}

/** The ids of `pair` in this file, null unless it has both. */
export function pairIds(tracks: Track[], pair: TrackPair): { aid?: number; sid?: number | 'no' } | null {
  if (!tracks.length) return null;
  const aid = pair.audio && matching(tracks.filter((t) => t.type === 'audio'), pair.audio)?.id;
  const sid = pair.sub === 'off' ? 'no' : pair.sub && matching(nativeSubs(tracks), pair.sub)?.id;
  return (pair.audio && !aid) || (pair.sub && !sid) ? null : { aid, sid };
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
