import { afterEach, describe, expect, it, vi } from 'vitest';
import { captionAt, choices, followCaptions, onlineSubs, parseSrt } from './onlineSubtitles.svelte';
import type { Media } from './handoff';

const valid = 'https://subs5.strem.io/en/download/subencoding-stremio-utf8/src-api/file/1';
const sub = { url: valid, lang: 'eng', season: 1, episode: 3 };
const episode = {
  kind: 'episode', item: { series: { name: 'Show', imdbId: 'tt0000002' } }, episode: { season: 1, number: 3 },
} as Media;
const srt = '1\r\n00:00:01,050 --> 00:00:02,300\r\n<i>One</i>\r\nTwo\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nEnd';

afterEach(() => {
  if (onlineSubs.enabled) onlineSubs.toggle();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('Online subtitle tracks', () => {
  it('groups trusted downloads by language for this exact episode and keeps alternatives', () => {
    const results = choices([
      sub, { ...sub, url: valid + '2', g: '142' }, { ...sub, lang: 'fra' },
      { ...sub, lang: 'ita', url: 'https://unrelated.test/file' }, { ...sub, lang: 'spa', episode: 2 },
      { ...sub, lang: 'deu', season: 2 }, { ...sub, lang: 'zzz', url: valid + '?x' },
    ], 1, 3, 'fra');
    expect(results.map(x => x.lang)).toEqual(['fra', 'eng']);
    expect(results[1].urls).toEqual([valid + '2', valid]);
  });

  it('follows the player clock across pauses, gaps, boundaries and backwards seeks', () => {
    const cues = parseSrt(srt);
    expect([0, 1.05, 2.3, 3, 4, 1.5].map(t => captionAt(cues, t))).toEqual(['', 'One\nTwo', '', 'End', '', 'One\nTwo']);
    expect(parseSrt('invalid\n\n1\n00:00:03,000 --> 00:00:01,000\nInvalid')).toEqual([]);
  });

  it('keeps overlapping lines through nested end times and backwards seeks', () => {
    const cues = parseSrt('00:00:00,000 --> 00:00:10,000\nA\n\n00:00:03,000 --> 00:00:05,000\nB');
    expect([4, 6, 10, 4].map(time => captionAt(cues, time))).toEqual(['A\nB', 'A', '', 'A\nB']);
  });

  it('shows short cues between player ticks and cancels scheduled changes on pause or seek', () => {
    vi.useFakeTimers();
    const cues = parseSrt('00:00:01,050 --> 00:00:01,220\nShort');
    const display = vi.fn();
    const stop = followCaptions(cues, 1, true, display);
    vi.advanceTimersByTime(250);
    expect(display.mock.calls.flat()).toEqual(['', 'Short', '']);
    stop();
    const seek = followCaptions(cues, 1, true, display);
    seek();
    const pause = followCaptions(cues, 1.1, false, display);
    vi.advanceTimersByTime(500);
    expect(display.mock.calls.flat()).toEqual(['', 'Short', '', '', 'Short']);
    pause();
  });

  it('discovers choices automatically only for identified movies or numbered episodes and downloads on selection', async () => {
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ subtitles: [sub] })).mockResolvedValueOnce(new Response(srt));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.start(episode);
    onlineSubs.toggle({ kind: 'live' } as Media);
    onlineSubs.start({ ...episode, episode: { season: null, number: null } } as Media);
    expect(fetch).not.toHaveBeenCalled();
    onlineSubs.start(episode);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toHaveLength(1));
    expect(fetch.mock.calls.map(([url]) => url)).toEqual(['https://opensubtitles-v3.strem.io/subtitles/series/tt0000002:1:3.json']);
    const ready = vi.fn();
    await onlineSubs.select(-1, ready, vi.fn());
    expect(ready).toHaveBeenCalledOnce();
    expect(onlineSubs.tracks([{ type: 'sub', id: 1, selected: true }]).map(t => t.selected)).toEqual([false, true]);
    expect(onlineSubs.text(1.5)).toBe('One\nTwo');
    onlineSubs.clear();
    expect(onlineSubs.text(1.5)).toBe('');
    onlineSubs.start();
    expect(onlineSubs.tracks([])).toEqual([]);
  });

  it('discards late subtitle downloads when an episode changes', async () => {
    let resolve!: (response: Response) => void;
    const pending = new Promise<Response>(done => (resolve = done));
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ subtitles: [sub] })).mockReturnValueOnce(pending);
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(episode);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toHaveLength(1));
    const ready = vi.fn();
    const work = onlineSubs.select(-1, ready, vi.fn());
    await onlineSubs.select(-1, ready, vi.fn());
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(onlineSubs.tracks([])[0].title).toContain('…');
    onlineSubs.start();
    resolve(new Response(srt));
    await work;
    expect(ready).not.toHaveBeenCalled();
    expect(onlineSubs.text(1.5)).toBe('');
  });
});
