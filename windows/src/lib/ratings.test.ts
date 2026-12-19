import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Movie, Series } from './models';
import { identity, matchTitle, readText, score } from './onlineTitles';
import { rated, ratings } from './ratings.svelte';

const movie = (name: string, rating: number | null = null) => ({ name, rating, stream: 'test:local' } as Movie);
const first = { id: 'tt0000001', name: 'Film', type: 'movie', releaseInfo: '1989' };
const remake = { ...first, id: 'tt0000002', releaseInfo: '2021' };

afterEach(() => {
  if (ratings.enabled) ratings.toggle();
  vi.unstubAllGlobals();
});

describe('IMDb matching', () => {
  it('matches type, normalized name and release year, never the first ambiguous hit', () => {
    const query = identity(movie('FR | Fílm (2021) [1080p]'))!;
    expect(query).toMatchObject({ kind: 'movie', name: 'Fílm', year: 2021 });
    expect(matchTitle(query, [first, remake])).toEqual(remake.id);
    expect(matchTitle(identity(movie('Film'))!, [first, remake])).toBeNull();
    expect(matchTitle(query, [{ ...remake, type: 'series' }, { ...remake, name: 'Film 2' }])).toBeNull();
    expect(matchTitle(identity({ name: 'Film', year: 2021 } as Series)!, [{ ...remake, type: 'series', releaseInfo: '2021–2023' }])).toBe(remake.id);
    expect(identity(movie('Blade Runner 2049'))?.name).toBe('Blade Runner 2049');
  });

  it('only requests public titles after opt-in and shares pending and completed requests', async () => {
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ metas: [first, remake] }))
      .mockResolvedValueOnce(Response.json({ meta: { ...remake, imdbRating: '8.4' } }));
    vi.stubGlobal('fetch', fetch);
    const title = movie('Film (2021)', 6);
    await ratings.load(title, () => true);
    expect(fetch).not.toHaveBeenCalled();
    ratings.toggle();
    await ratings.load(movie('https://invalid.test/'), () => true);
    await ratings.load(movie('token=invalid'), () => true);
    await ratings.load(movie('Hidden'), () => false);
    await Promise.all([ratings.load(title, () => true), ratings.load({ ...title }, () => true)]);
    await ratings.load(title, () => true);
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([
      'https://v3-cinemeta.strem.io/catalog/movie/top/search=Film.json',
      'https://v3-cinemeta.strem.io/meta/movie/tt0000002.json',
    ]);
    expect(fetch.mock.calls[0][1]).toMatchObject({ credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error' });
    expect(ratings.value(title)).toBe(8.4);
    ratings.toggle();
    expect(ratings.value(title)).toBe(6);
  });

  it('uses a supplied IMDb ID directly and preserves provider data when unavailable', async () => {
    ratings.toggle();
    const title = { ...movie('Film', 6.7), imdbId: first.id };
    const fetch = vi.fn().mockRejectedValueOnce(Error('offline')).mockResolvedValueOnce(Response.json({ meta: { ...first, imdbRating: '8' } }));
    vi.stubGlobal('fetch', fetch);
    await ratings.load(title, () => true);
    expect(ratings.value(title)).toBe(6.7);
    await ratings.load(title, () => true);
    expect(ratings.value(title)).toBe(8);
    expect(fetch.mock.calls[0][0]).toBe('https://v3-cinemeta.strem.io/meta/movie/tt0000001.json');
  });

  it('checks provider scores before filtering and advances past failed and duplicate lookups', async () => {
    const title = { ...movie('Film', 6), imdbId: first.id };
    const repeated = Array.from({ length: 40 }, () => ({ ...title }));
    const rows = [...repeated, ...Array.from({ length: 40 }, (_, i) => movie('Other ' + i))];
    const attempted = new Set<string>();
    const fetch = vi.fn().mockResolvedValueOnce(Response.json({ meta: { ...first, imdbRating: '8.4' } }))
      .mockRejectedValue(Error('offline'));
    vi.stubGlobal('fetch', fetch);
    ratings.toggle();
    expect(rated([title], i => i, 'source', 8)).toEqual([]);
    const page = ratings.batch(rows, i => i, attempted);
    expect(page.chunk).toHaveLength(40);
    expect(page.remaining).toBe(true);
    await Promise.all(page.chunk.map(t => ratings.load(t)));
    expect(fetch).toHaveBeenCalledTimes(40);
    expect(rated([title], i => i, 'source', 8)).toEqual([title]);
    expect(ratings.batch(rows, i => i, attempted)).toEqual({ chunk: [rows.at(-1)], remaining: false });
    expect(ratings.batch(rows, i => i, new Set()).chunk).toHaveLength(40);
  });

  it('ignores malformed score types', () => {
    expect([true, [8], { value: 8 }].map(score)).toEqual([null, null, null]);
  });

  it('bounds response size', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('abcd')));
    await expect(readText('https://invalid.test', 3)).rejects.toThrow('too large');
  });
});

it('keeps catalogue order on ties, puts unknown scores last in both directions and filters inclusively', () => {
  const items = [movie('A'), movie('B', 8), movie('C', 5), movie('D', 8), movie('E', 0)];
  const names = (order: 'low' | 'high' | 'source', minimum = 0) => rated(items, i => i, order, minimum).map(i => i.name).join('');
  expect(names('high')).toBe('BDCAE');
  expect(names('low')).toBe('CBDAE');
  expect(names('low', 8)).toBe('BD');
  expect(names('source', 5)).toBe('BCD');
  expect(names('source')).toBe('ABCDE');
  expect([0, 10.1, Infinity, NaN, 'N/A'].map(score)).toEqual([null, null, null, null, null]);
});
