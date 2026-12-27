import { expect, it, vi } from 'vitest';
import { library } from './library.svelte';

it('removing a title from Continue watching preserves its progress until it is played again', () => {
  const film = { kind: 'movie', id: 'm' } as const;
  library.record('m', film, 180, 600, true);
  expect(library.continuing).toHaveLength(1);
  library.dismiss('m');
  expect(library.continuing).toEqual([]);
  expect(library.startAt('m')).toBe(180);
  library.record('m', film, 210, 600, true);
  expect(library.continuing).toEqual([]);
  library.resumed('m');
  expect(library.continuing).toHaveLength(1);
});

it('stars a channel through any of its feeds and takes them all out at once', () => {
  const list = library.favoriteLists[0].id;
  const row = { id: 'hd', variants: [{ id: 'hd' }, { id: 'sd' }] } as Parameters<typeof library.isFavoriteRow>[0];
  expect(library.isFavoriteRow(row)).toBe(false);
  library.toggleRow(list, row, 'sd');
  expect(library.isFavoriteRow(row)).toBe(true);
  expect(library.savedFeeds(list, row)).toEqual(['sd']);
  library.toggleFavorite(list, 'hd');
  library.toggleRow(list, row);
  expect(library.savedFeeds(list, row)).toEqual([]);
  library.toggleRow(list, { id: 'solo' });
  expect(library.savedFeeds(list, { id: 'solo' })).toEqual(['solo']);
  library.toggleRow(list, { id: 'solo' });
  expect(library.savedFeeds('missing', { id: 'solo' })).toEqual([]);
});

it('drops the address of the episodes an earlier version or a backup saved', async () => {
  const episode = { id: '1', title: 'Pilot', season: 1, number: 1, stream: 'http://tv.test/series/user/secret/1.mkv', plot: 'Long', thumbnail: 'http://tv.test/1.jpg?token=secret' };
  const stored = new Map([['progress', JSON.stringify({ 's/1': { position: 130, duration: 2700, updated: 1, watched: false, resume: { kind: 'episode', series: 's', episode } } })]]);
  vi.stubGlobal('localStorage', { getItem: (key: string) => stored.get(key) ?? null, setItem: (key: string, value: string) => void stored.set(key, value), removeItem: (key: string) => void stored.delete(key) });
  vi.resetModules();
  const { library: reloaded } = await import('./library.svelte');
  expect(reloaded.startAt('s/1')).toBe(130);
  expect(reloaded.progress['s/1'].resume).toMatchObject({ episode: { id: '1', title: 'Pilot', season: 1, number: 1 } });
  expect(stored.get('progress')).not.toContain('secret');
  reloaded.record('s/1', { kind: 'episode', series: 's', episode: episode as never }, 200, 2700, true);
  expect(stored.get('progress')).toContain('200');
  expect(stored.get('progress')).not.toContain('secret');
  vi.unstubAllGlobals();
});

it('starts with a backup that holds broken progress, and keeps the rest', async () => {
  const good = { position: 90, duration: 600, updated: 1, watched: false, resume: { kind: 'movie', id: 'm' } };
  for (const [progress, kept] of [[{ bad: {}, none: null, half: { ...good, resume: { kind: 'episode', series: 's' } }, m: good }, ['m']], [null, []]] as const) {
    vi.stubGlobal('localStorage', { getItem: (key: string) => (key === 'progress' ? JSON.stringify(progress) : null), setItem: () => {}, removeItem: () => {} });
    vi.resetModules();
    const { library: reloaded } = await import('./library.svelte');
    expect(Object.keys(reloaded.progress)).toEqual(kept);
  }
  vi.unstubAllGlobals();
});
