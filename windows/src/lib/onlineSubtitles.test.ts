import { afterEach, describe, expect, it, vi } from 'vitest';
import { captionAt, choices, followCaptions, onlineSubs, parseSrt } from './onlineSubtitles.svelte';
import { i18n } from './i18n.svelte';
import type { Media } from './handoff';
import { searchTitles } from './onlineTitles';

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
  it('lists Thai subtitles first when the app is in Thai', async () => {
    i18n.set('th');
    try {
      vi.stubGlobal('fetch', vi.fn().mockResolvedValueOnce(Response.json({ subtitles: [sub, { ...sub, lang: 'tha' }] })));
      onlineSubs.toggle(episode);
      await vi.waitFor(() => expect(onlineSubs.tracks([]).map(track => track.lang)).toEqual(['tha', 'eng']));
    } finally {
      i18n.set('auto');
    }
  });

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

  it('offers the original and the remake for a French title, without guessing by year alone', async () => {
    const movie = { kind: 'movie', item: { id: 'm', movie: { name: 'Le Roi Lion (1994)', stream: 'test:local' } } } as Media;
    const original = { type: 'movie', name: 'The Lion King', releaseInfo: '1994', id: 'tt0110357' };
    const remake = { ...original, releaseInfo: '2019', id: 'tt6105098' };
    const metas = [
      remake, original, original, { ...original, type: 'series', id: 'tt0000001' },
      { ...original, id: 'invalid' }, { ...original, id: 'tt0000002', name: '' },
    ];
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ metas }))
      .mockRejectedValueOnce(Error('offline'))
      .mockResolvedValueOnce(Response.json({ subtitles: [{ url: valid, lang: 'fra', season: 0, episode: 0 }] }));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(movie);
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    expect(onlineSubs.unmatched).toBe(true);
    expect(onlineSubs.failed).toBe(false);
    expect(onlineSubs.matches).toEqual([
      { id: original.id, name: original.name, year: '1994' },
      { id: remake.id, name: remake.name, year: '2019' },
    ]);
    onlineSubs.start(movie, 'tt0000001');
    onlineSubs.start(episode, original.id);
    expect(fetch).toHaveBeenCalledTimes(1);
    onlineSubs.start(movie, original.id);
    await vi.waitFor(() => expect(onlineSubs.failed).toBe(true));
    expect(onlineSubs.unmatched).toBe(false);
    expect(onlineSubs.matches).toEqual([]);
    onlineSubs.retry(movie);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toMatchObject([{ lang: 'fra' }]));
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([
      'https://v3-cinemeta.strem.io/catalog/movie/top/search=Le%20Roi%20Lion.json',
      'https://opensubtitles-v3.strem.io/subtitles/movie/tt0110357.json',
      'https://opensubtitles-v3.strem.io/subtitles/movie/tt0110357.json',
    ]);
  });

  it('uses only a safe manual title for a series search and requires selection even for an exact match', async () => {
    const match = { type: 'series', id: 'tt0000003', name: 'Alternative', releaseInfo: '2021–2023' };
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ subtitles: [] }))
      .mockRejectedValueOnce(Error('offline'))
      .mockResolvedValueOnce(Response.json({ metas: [match] }))
      .mockResolvedValueOnce(Response.json({ subtitles: [sub] }));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.searchTitle(episode, match.name);
    expect(fetch).not.toHaveBeenCalled();
    onlineSubs.toggle(episode);
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    expect(onlineSubs.unmatched).toBe(false);
    onlineSubs.searchTitle(episode, 'https://unrelated.test/');
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    expect(onlineSubs.unmatched).toBe(true);
    expect(fetch).toHaveBeenCalledTimes(1);
    onlineSubs.searchTitle(episode, match.name);
    await vi.waitFor(() => expect(onlineSubs.failed).toBe(true));
    onlineSubs.retry(episode);
    await vi.waitFor(() => expect(onlineSubs.matches).toEqual([{ id: match.id, name: match.name, year: '2021' }]));
    expect(fetch).toHaveBeenCalledTimes(3);
    onlineSubs.start(episode, match.id);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toHaveLength(1));
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([
      'https://opensubtitles-v3.strem.io/subtitles/series/tt0000002:1:3.json',
      'https://v3-cinemeta.strem.io/catalog/series/top/search=Alternative.json',
      'https://v3-cinemeta.strem.io/catalog/series/top/search=Alternative.json',
      'https://opensubtitles-v3.strem.io/subtitles/series/tt0000003:1:3.json',
    ]);
  });

  it('ignores a late movie lookup and offers no series search for an unnumbered episode', async () => {
    const movie = { kind: 'movie', item: { movie: { name: 'Film', stream: 'test:local' } } } as Media;
    const unnumbered = { ...episode, episode: { season: null, number: null } } as Media;
    let resolve!: (response: Response) => void;
    const fetch = vi.fn().mockReturnValueOnce(new Promise<Response>(done => (resolve = done)));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(movie);
    onlineSubs.start(unnumbered);
    expect(fetch.mock.calls[0][1].signal.aborted).toBe(true);
    resolve(Response.json({ metas: [{ type: 'movie', id: 'tt0000001', name: 'Film' }] }));
    onlineSubs.searchTitle(movie, 'Other');
    onlineSubs.searchTitle(unnumbered, 'Other');
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    expect(fetch).toHaveBeenCalledOnce();
    expect(onlineSubs.unnumbered).toBe(true);
    expect(onlineSubs.unmatched).toBe(false);
    expect(onlineSubs.matches).toEqual([]);
    onlineSubs.start();
    expect(onlineSubs.unnumbered).toBe(false);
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

describe('Changing the title for this playback', () => {
  const match = { type: 'series', id: 'tt0000003', name: 'Alternative', releaseInfo: '2021' };
  const query = { name: match.name, kind: 'series', year: null, id: null };

  it('keeps captions through a failed search and a failed replacement download', async () => {
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ subtitles: [sub] }))
      .mockResolvedValueOnce(new Response(srt))
      .mockRejectedValueOnce(Error('offline'))
      .mockResolvedValueOnce(Response.json({ metas: [match] }))
      .mockResolvedValueOnce(Response.json({ subtitles: [{ ...sub, url: valid + '2', lang: 'fra' }] }))
      .mockRejectedValueOnce(Error('offline'))
      .mockResolvedValueOnce(new Response(srt.replace('One', 'Un')));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(episode);
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    await onlineSubs.select(-1, vi.fn(), vi.fn());
    onlineSubs.searchTitle(episode, match.name);
    await vi.waitFor(() => expect(onlineSubs.failed).toBe(true));
    expect(onlineSubs.text(1.5)).toContain('One');
    expect(onlineSubs.tracks([])).toMatchObject([{ lang: 'eng', selected: true }]);
    onlineSubs.retry(episode);
    await vi.waitFor(() => expect(onlineSubs.matches).toHaveLength(1));
    onlineSubs.start(episode, match.id);
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    const replacement = onlineSubs.tracks([]).find(track => track.lang === 'fra')!;
    expect(replacement.selected).toBe(false);
    const failed = vi.fn();
    await onlineSubs.select(replacement.id, vi.fn(), failed);
    expect(failed).toHaveBeenCalledOnce();
    expect(onlineSubs.text(1.5)).toContain('One');
    expect(onlineSubs.tracks([]).filter(track => track.selected)).toMatchObject([{ lang: 'eng' }]);
    await onlineSubs.select(replacement.id, vi.fn(), failed);
    expect(onlineSubs.text(1.5)).toContain('Un');
    expect(onlineSubs.tracks([])).toMatchObject([{ lang: 'fra', selected: true }]);
    onlineSubs.start();
    expect(onlineSubs.cues).toHaveLength(0);
  });

  it('removes previous choices after an empty result but keeps playing the selected captions', async () => {
    const fetch = vi.fn()
      .mockResolvedValueOnce(Response.json({ subtitles: [sub, { ...sub, lang: 'fra', url: valid + '2' }] }))
      .mockResolvedValueOnce(new Response(srt))
      .mockResolvedValueOnce(Response.json({ metas: [match] }))
      .mockResolvedValueOnce(Response.json({ subtitles: [] }));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(episode);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toHaveLength(2));
    await onlineSubs.select(-1, vi.fn(), vi.fn());
    onlineSubs.searchTitle(episode, match.name);
    await vi.waitFor(() => expect(onlineSubs.matches).toHaveLength(1));
    onlineSubs.start(episode, match.id);
    await vi.waitFor(() => expect(onlineSubs.empty).toBe(true));
    expect(onlineSubs.tracks([])).toMatchObject([{ lang: 'eng', selected: true }]);
    expect(onlineSubs.text(1.5)).toContain('One');
    onlineSubs.clear();
    expect(onlineSubs.tracks([])).toEqual([]);
    await onlineSubs.select(-2, vi.fn(), vi.fn());
    expect(fetch).toHaveBeenCalledTimes(4);
  });

  it.each(['different', 'same', 'empty'])('finishes a selection made during lookup with %s results', async result => {
    const subtitles = result === 'empty' ? [] : result === 'same' ? [sub] : [{ ...sub, lang: 'fra', url: valid + '2' }];
    let finish!: (response: Response) => void;
    const fetch = vi.fn()
      .mockResolvedValueOnce(Response.json({ subtitles: [sub] }))
      .mockResolvedValueOnce(Response.json({ metas: [match] }))
      .mockResolvedValueOnce(Response.json({ subtitles }))
      .mockReturnValueOnce(new Promise<Response>(resolve => (finish = resolve)));
    vi.stubGlobal('fetch', fetch);
    onlineSubs.toggle(episode);
    await vi.waitFor(() => expect(onlineSubs.tracks([])).toHaveLength(1));
    onlineSubs.searchTitle(episode, match.name);
    await vi.waitFor(() => expect(onlineSubs.matches).toHaveLength(1));
    onlineSubs.start(episode, match.id);
    expect(onlineSubs.loading).toBe(true);
    const ready = vi.fn();
    const failed = vi.fn();
    const download = onlineSubs.select(-1, ready, failed);
    await vi.waitFor(() => expect(onlineSubs.loading).toBe(false));
    finish(new Response(srt));
    await download;
    expect(ready).toHaveBeenCalledOnce();
    expect(failed).not.toHaveBeenCalled();
    expect(onlineSubs.text(1.5)).toContain('One');
    const tracks = onlineSubs.tracks([]);
    expect(tracks.filter(track => track.selected)).toMatchObject([{ id: -1, lang: 'eng' }]);
    expect(tracks.filter(track => !track.selected).map(track => track.lang)).toEqual(result === 'different' ? ['fra'] : []);
  });

  it('offers an exact title even after ten other results', async () => {
    const others = Array.from({ length: 10 }, (_, i) => ({ ...match, name: 'Other', id: 'tt123456' + i }));
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({ metas: [...others, match] })));
    const result = await searchTitles(query);
    expect(result.matches).toHaveLength(10);
    expect(result.matches[0].id).toBe(match.id);
  });

  it('matches each validated IMDb ID only once and ignores hidden controls', async () => {
    vi.stubGlobal('fetch', vi.fn()
      .mockResolvedValueOnce(Response.json({ metas: [match, match] }))
      .mockResolvedValueOnce(Response.json({ metas: [{ ...match, name: match.name + '\u202e' }] })));
    expect.soft((await searchTitles(query)).id).toBe(match.id);
    expect((await searchTitles(query)).id).toBeNull();
  });
});
