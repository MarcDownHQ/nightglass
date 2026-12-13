import { describe, expect, it } from 'vitest';
import { captionCorrection, initialSid, isCaption, subtitleChoice, type SubtitlePrefs } from './subtitles';
import type { Track } from './tracks';

const sub = (id: number, extra: Partial<Track> = {}): Track => ({ id, type: 'sub', selected: false, ...extra });
const cc = (id: number, selected = false): Track => sub(id, { codec: 'eia_608', selected });
const prefs = (extra: Partial<SubtitlePrefs> = {}): SubtitlePrefs => ({ lang: null, off: false, captions: false, ...extra });

describe('closed captions', () => {
  it('are the CEA-608 subtitle tracks', () => {
    expect(isCaption(cc(1))).toBe(true);
    expect(isCaption(sub(1, { codec: 'cea-608' }))).toBe(true);
    expect(isCaption(sub(1, { codec: 'cea-708' }))).toBe(true);
    expect(isCaption(sub(1, { codec: 'subrip' }))).toBe(false);
    expect(isCaption({ id: 1, type: 'video', selected: false, codec: 'eia_608' })).toBe(false);
  });

  it('are turned off when mpv picked them by itself', () => {
    expect(captionCorrection([cc(1, true)], prefs())).toBe('no');
  });

  it('stay when they were picked before', () => {
    expect(captionCorrection([cc(1, true)], prefs({ captions: true }))).toBeNull();
  });

  it('come on when they were picked before and nothing else is shown', () => {
    expect(captionCorrection([sub(1, { codec: 'subrip' }), cc(2)], prefs({ captions: true }))).toBe(2);
    expect(captionCorrection([cc(2)], prefs({ captions: true, off: true }))).toBeNull();
    expect(captionCorrection([sub(1, { selected: true }), cc(2)], prefs({ captions: true }))).toBeNull();
  });

  it('leave other subtitles alone', () => {
    expect(captionCorrection([sub(1, { selected: true }), cc(2)], prefs())).toBeNull();
    expect(captionCorrection([], prefs({ captions: true }))).toBeNull();
  });
});

describe('subtitle preference', () => {
  it('opens a file without subtitles once they were turned off', () => {
    expect(initialSid(prefs({ off: true }))).toBe('no');
    expect(initialSid(prefs())).toBe('auto');
  });

  it('remembers off, which turns captions off too', () => {
    expect(subtitleChoice([cc(1, true)], 'no', prefs({ lang: 'fr', captions: true }))).toEqual({ lang: 'fr', off: true, captions: false });
  });

  it('remembers captions without touching the language', () => {
    expect(subtitleChoice([cc(3)], 3, prefs({ lang: 'fr', off: true }))).toEqual({ lang: 'fr', off: false, captions: true });
  });

  it('remembers the language of other subtitles, and keeps the captions choice', () => {
    expect(subtitleChoice([sub(2, { lang: 'en' })], 2, prefs({ lang: 'fr', off: true, captions: true }))).toEqual({ lang: 'en', off: false, captions: true });
    expect(subtitleChoice([sub(2)], 2, prefs({ lang: 'fr' }))).toEqual({ lang: 'fr', off: false, captions: false });
  });
});
