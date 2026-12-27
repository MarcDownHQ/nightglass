import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, LiveItem } from '../lib/models';
import type { Track } from '../lib/tracks';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}), emitTo: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ setFullscreen: vi.fn(), isFullscreen: vi.fn(async () => false), listen: vi.fn(async () => () => {}) }) }));

const { player } = await import('../lib/player.svelte');
const { store } = await import('../lib/store.svelte');
const { hasTracks, phone, tracksSheet } = await import('./state.svelte');

const source = { id: 's', name: 'S', provider: 'm3u', config: {} };
const channels = ['One', 'Two', 'Three'].map((name) => ({ id: name, name, number: null, group: null, logo: null, epgId: null, stream: `test:${name}`, headers: {} }));
store.sources = [source];
store.catalogs = { s: { channels, movies: [], series: [] } as unknown as Catalog };
const [one, two] = ['One', 'Two'].map((name) => store.lineup.find((row) => row.channel.name === name)!) as [LiveItem, LiveItem];

describe('the sheet of tracks', () => {
  it('is not offered for a stream that stopped, whose tracks are still known', () => {
    const tracks = vi.spyOn(player, 'audioTracks', 'get').mockReturnValue([{}, {}] as Track[]);
    const stopped = vi.spyOn(player, 'stopped', 'get').mockReturnValue(false);
    expect(hasTracks()).toBe(true);
    stopped.mockReturnValue(true);
    expect(hasTracks()).toBe(false);
    tracks.mockRestore();
    stopped.mockRestore();
  });

  it('lists the tracks of now, not those of when it opened', () => {
    const tracks = vi.spyOn(player, 'tracks', 'get');
    const audio = (...langs: string[]) => tracks.mockReturnValue(langs.map((lang, i) => ({ type: 'audio', id: i + 1, title: lang, selected: i === 0 }) as Track));
    const shown = () => phone.sheet!.entries.map((e) => ('heading' in e ? e.heading : e.label));
    player.current = { id: one.id, title: 'One', subtitle: '', url: 'test:One', live: true, item: one };
    audio('Alpha', 'Beta');
    tracksSheet();
    expect(shown().join()).toMatch(/Alpha.*Beta/);
    audio('Beta', 'Gamma');
    expect(shown().join()).not.toMatch(/Alpha/);
    expect(phone.sheet!.tracks).toBe(one.id);
    phone.sheet = null;
    player.current = null;
    tracks.mockRestore();
  });
});

describe('the mini player opened from a page', () => {
  const tune = vi.spyOn(store, 'tune').mockResolvedValue(undefined);

  afterEach(() => {
    phone.pages = [];
    phone.watching = false;
    phone.item = null;
    player.current = null;
    player.error = null;
    tune.mockClear();
  });

  it.each([
    ['Search', [{ kind: 'search' }]],
    ['a schedule', [{ kind: 'schedule', item: two }]],
    ['details over Search', [{ kind: 'search' }, { kind: 'movie', item: {} }]],
    ['Sources', [{ kind: 'sources' }]],
  ] as unknown as [string, typeof phone.pages][])('shows what plays over %s without tuning it again', (_, pages) => {
    phone.watch(one, { title: 'Favorites', list: [one, two] });
    tune.mockClear();
    phone.watching = false;
    for (const page of pages) phone.open(page);
    phone.reveal(one);
    expect(phone.page).toBeUndefined();
    expect(phone.watching).toBe(true);
    expect(phone.item).toBe(one);
    expect(phone.zap.title).toBe('Favorites');
    expect(phone.zap.list.map((row) => row.id)).toEqual([one.id, two.id]);
    expect(tune).not.toHaveBeenCalled();
  });

  it('keeps the error of a stream that stopped', () => {
    player.error = 'Stream ended.';
    phone.open({ kind: 'search' });
    phone.reveal(one);
    expect(phone.page).toBeUndefined();
    expect(player.error).toBe('Stream ended.');
    expect(tune).not.toHaveBeenCalled();
  });
});
