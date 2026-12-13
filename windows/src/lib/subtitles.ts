import type { Track } from './tracks';

/** What is remembered of the subtitle tracks picked, for every next file. */
export interface SubtitlePrefs {
  /** Language of the last subtitles picked; mpv selects it by itself. */
  lang: string | null;
  /** Subtitles turned off: none on the next file. */
  off: boolean;
  /** Closed captions picked: shown on the next file that carries them. */
  captions: boolean;
}

/** Closed captions carried in the video (CEA-608), which mpv lists as a subtitle track once it meets them. */
export function isCaption(track: Track): boolean {
  return track.type === 'sub' && (track.codec === 'eia_608' || track.codec === 'cea-608' || track.codec === 'cea-708');
}

/** The `sid` a file opens with. */
export function initialSid(prefs: SubtitlePrefs): 'no' | 'auto' {
  return prefs.off ? 'no' : 'auto';
}

/**
 * The subtitle track to switch to once the tracks are known, null to leave mpv's choice: closed captions are an
 * accessibility aid, shown only to those who picked them.
 */
export function captionCorrection(tracks: Track[], prefs: SubtitlePrefs): number | 'no' | null {
  const subs = tracks.filter((t) => t.type === 'sub');
  const selected = subs.find((t) => t.selected);
  if (selected && isCaption(selected) && !prefs.captions) return 'no';
  if (!selected && prefs.captions && !prefs.off) return subs.find(isCaption)?.id ?? null;
  return null;
}

/** What picking subtitle track `id` (or none) makes the preference. */
export function subtitleChoice(tracks: Track[], id: number | 'no', prefs: SubtitlePrefs): SubtitlePrefs {
  if (id === 'no') return { lang: prefs.lang, off: true, captions: false };
  const track = tracks.find((t) => t.type === 'sub' && t.id === id);
  if (track && isCaption(track)) return { lang: prefs.lang, off: false, captions: true };
  return { lang: track?.lang ?? prefs.lang, off: false, captions: prefs.captions };
}
