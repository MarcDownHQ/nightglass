import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
const listen = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { library } from './library.svelte';
import { LiveTabs } from './liveTabs.svelte';
import { dial, nav } from './nav.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { multiview } from './tilesState.svelte';
import { hole } from './video.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'tile')![1];
const said = (tile: number, event: string, more = {}) => receive({ payload: { tile, event, ...more } });

describe('Live and Multi-view', () => {
  beforeEach(async () => {
    vi.stubGlobal('devicePixelRatio', 1);
    nav.section = 'live';
    store.sources = [{ id: 's', name: 'Test', provider: 'p', config: {} }];
    const channels = [
      { id: 'fr3', name: 'France 3', group: 'National', number: 3, stream: 'test:0' },
      { id: 'cnews', name: 'CNews', group: 'News', number: 14, stream: 'test:1' },
    ];
    store.catalogs = { s: { channels } as Catalog };
    await store.tune(store.lineup[0]);
    await multiview.show();
    invoke.mockClear();
  });

  afterEach(async () => {
    if (multiview.open) await multiview.close('sync');
    player.stop();
    invoke.mockReset();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('filters within a category by name or number, independently for each picker', () => {
    const live = new LiveTabs();
    const tiles = new LiveTabs();
    live.tab = 'cat:national';
    live.query = '  FrânCE ';
    tiles.query = '14';
    expect(live.filtered.map((c) => c.channel.name)).toEqual(['France 3']);
    expect(tiles.filtered.map((c) => c.channel.name)).toEqual(['CNews']);
    live.query = 'news';
    expect(live.filtered).toEqual([]);
    live.query = '';
    expect(live.filtered).toHaveLength(1);
  });

  it('gives every list and category with its channels, without the empty ones, and all of them last', () => {
    const rows = () => new LiveTabs().rows.map((r) => [r.id, r.items.map((c) => c.channel.name)]);
    const [france, news] = store.lineup;
    library.recents = [];
    expect(rows()).toEqual([
      ['cat:national', ['France 3']],
      ['cat:news', ['CNews']],
      ['all', ['France 3', 'CNews']],
    ]);
    library.recents = [news.id, france.id];
    expect(rows()[0]).toEqual(['recent', ['CNews', 'France 3']]);
    library.recents = [];
  });

  it('comes back without the channels of a removed source, on one that is left', async () => {
    store.sources = [...store.sources, { id: 'z', name: 'Backup', provider: 'p', config: {} }];
    store.catalogs = { ...store.catalogs, z: { channels: [{ id: 'z1', name: 'Arena 1', group: null, number: 1, stream: 'test:z' }] } as unknown as Catalog };
    const gone = store.allChannels.find((c) => c.source.id === 'z')!;
    await multiview.assign(1, gone);
    await multiview.focus(1);
    expect(multiview.tiles[multiview.active].item?.id).toBe(gone.id);
    await multiview.close();
    store.remove(store.sources[1]);
    await multiview.show();
    expect(multiview.tiles.map((t) => t.item?.source.id ?? null)).toEqual(['s', null, null, null]);
    expect(multiview.active).toBe(0);
  });

  it('comes back without a channel whose category was locked meanwhile', async () => {
    const news = store.allChannels.find((c) => c.channel.name === 'CNews')!;
    await multiview.assign(1, news);
    await multiview.close();
    library.pinHash = 'x';
    library.lockedGroups.add('news');
    await multiview.show();
    expect(multiview.tiles.map((t) => t.item?.channel.name ?? null)).toEqual(['France 3', null, null, null]);
    library.pinHash = null;
    library.lockedGroups.clear();
  });

  it('promotes only the chosen tile without tuning the original channel first', async () => {
    await multiview.show();
    const picked = store.lineup[1];
    await multiview.assign(1, picked);
    const tune = vi.spyOn(store, 'tune').mockResolvedValue(undefined);
    await multiview.watchAlone(1, picked);
    expect(multiview.open).toBe(false);
    expect(tune).toHaveBeenCalledExactlyOnceWith(picked);
    expect(nav.section).toBe('live');
  });

  it('waits for a starting tile before closing and skips repeated positioning', async () => {
    let finish!: () => void;
    const starting = new Promise<void>((done) => (finish = done));
    invoke.mockImplementation(async (name) => name === 'tile_play' ? starting : null);
    const rect = { x: 10, y: 20, w: 400, h: 225, radius: 12 };
    multiview.place(0, rect);
    try {
      await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('tile_play', expect.objectContaining({
        load: expect.objectContaining({ volume: 100 }),
      })));
      multiview.place(0, { ...rect });
      const closing = multiview.close();
      await Promise.resolve();
      const early = invoke.mock.calls.some(([name]) => name === 'tile_close');
      finish();
      await closing;
      expect(early).toBe(false);
      expect(invoke.mock.calls.map(([name]) => name)).not.toContain('tile_leaves');
      expect(invoke).toHaveBeenCalledWith('tile_close', { index: null });
      expect(invoke.mock.calls.map(([name]) => name)).not.toContain('tile_rect');
    } finally {
      finish();
    }
  });

  describe('A tile given another channel', () => {
    const rect = { x: 10, y: 20, w: 400, h: 225, radius: 12 };
    const commands = () => invoke.mock.calls.map(([name]) => name).filter((name) => name.startsWith('tile_'));
    beforeEach(async () => {
      multiview.place(0, rect);
      await vi.waitFor(() => expect(commands()).toContain('tile_play'));
      said(0, 'playback-restart');
      invoke.mockClear();
    });

    it('silences the one before, and stays silent when the new one is refused', async () => {
      const news = store.lineup[1];
      vi.spyOn(store, 'playable').mockRejectedValue({ prompt: { message: 'Sign in', url: null, code: null, retryIn: null } });
      await multiview.assign(0, news);
      expect(commands()).toEqual(['tile_close']);
      expect(multiview.tiles[0]).toMatchObject({ item: { id: news.id }, loading: false });
      expect(multiview.tiles[0].error).toBeTruthy();
      said(0, 'playback-restart');
      expect(multiview.tiles[0].error).toBeTruthy();
      expect(multiview.playing(0)).toBe(false);
    });

    it('does not take what the one before says for its own', async () => {
      const news = store.lineup[1];
      const original = await store.playable(news);
      let resolve!: (p: typeof original) => void;
      vi.spyOn(store, 'playable').mockReturnValueOnce(new Promise((done) => (resolve = done)));
      const assigning = multiview.assign(0, news);
      said(0, 'playback-restart');
      expect(multiview.tiles[0].loading).toBe(true);
      said(0, 'end-file', { reason: 'error', error: 'reset' });
      expect(multiview.tiles[0].reconnecting).toBe(0);
      resolve(original);
      await assigning;
      expect(commands()).toEqual(['tile_close', 'tile_opens', 'tile_play']);
      said(0, 'playback-restart');
      expect(multiview.playing(0)).toBe(true);
    });

    it('plays nothing when the tile was told something else while its account was let go of', async () => {
      invoke.mockImplementation(async (name: string) => (name === 'tile_opens' ? false : undefined));
      await multiview.assign(0, store.lineup[1]);
      expect(commands()).toEqual(['tile_close', 'tile_opens']);
    });

    it('closes at once a tile whose account is still being let go of', async () => {
      let opens!: (yes: boolean) => void;
      invoke.mockImplementation(async (name: string) => {
        if (name === 'tile_opens') return new Promise((done) => (opens = done));
        if (name === 'tile_leaves') opens(false);
      });
      void multiview.assign(0, store.lineup[1]);
      await vi.waitFor(() => expect(commands()).toContain('tile_opens'));
      await multiview.close('sync');
      expect(commands()).toEqual(['tile_close', 'tile_opens', 'tile_leaves', 'tile_close']);
    });

    it('asks a refused channel again only when the account has a connection left', async () => {
      vi.useFakeTimers();
      try {
        let active = 1;
        let fails = false;
        invoke.mockImplementation(async (name: string) => {
          if (name === 'connections' && fails) throw 'Connection failed.';
          return name === 'connections' ? { active, max: 1 } : undefined;
        });
        said(0, 'end-file', { reason: 'error', error: 'HTTP 458' });
        await vi.advanceTimersByTimeAsync(10_000);
        expect(commands()).toEqual([]);
        expect(multiview.tiles[0]).toMatchObject({ loading: false, error: 'HTTP 458: all connections in use' });
        multiview.retry(0);
        await vi.advanceTimersByTimeAsync(0);
        invoke.mockClear();
        fails = true;
        said(0, 'end-file', { reason: 'error', error: 'HTTP 458' });
        await vi.advanceTimersByTimeAsync(10_000);
        expect(commands()).toEqual([]);
        expect(multiview.tiles[0]).toMatchObject({ loading: false, error: 'HTTP 458' });
        multiview.retry(0);
        await vi.advanceTimersByTimeAsync(0);
        invoke.mockClear();
        fails = false;
        active = 0;
        said(0, 'end-file', { reason: 'error', error: 'HTTP 458' });
        await vi.advanceTimersByTimeAsync(4_100);
        expect(commands()).toContain('tile_play');
      } finally {
        vi.useRealTimers();
      }
    });

    it('opens no more channels than the account allows, unless asked again', async () => {
      store.catalogs = { s: { ...store.catalogs.s, account: { maxConnections: 1 } } as unknown as Catalog };
      await multiview.clear(2);
      multiview.place(1, rect);
      await multiview.assign(1, store.lineup[1]);
      expect(commands()).not.toContain('tile_play');
      expect(multiview.tiles[1]).toMatchObject({ loading: false, reconnecting: 0, error: 'This account allows one stream at a time.' });
      multiview.retry(1);
      await vi.waitFor(() => expect(commands()).toContain('tile_play'));
      multiview.tiles[0].error = 'gone';
      invoke.mockClear();
      await multiview.assign(1, store.lineup[0]);
      expect(commands()).toContain('tile_play');
      multiview.tiles[0].error = null;
      multiview.tiles[1].error = null;
      invoke.mockClear();
      vi.useFakeTimers();
      try {
        said(0, 'end-file', { reason: 'eof', error: null });
        await vi.advanceTimersByTimeAsync(1_000);
        expect(commands(), 'one that played is not turned away when it drops').toContain('tile_play');
      } finally {
        vi.useRealTimers();
      }
      await multiview.clear(1);
    });

    it('comes back with the first channels the account allows', async () => {
      const account = { maxConnections: null };
      multiview.place(1, rect);
      await multiview.assign(1, store.lineup[1]);
      await multiview.close('sync');
      store.catalogs = { s: { ...store.catalogs.s, account } as unknown as Catalog };
      await multiview.show();
      multiview.place(0, rect);
      multiview.place(1, rect);
      await vi.waitFor(() => expect(multiview.tiles[1].error).toContain('one stream at a time'));
      expect(multiview.tiles[0].error).toBeNull();
      await multiview.clear(1);
    });
  });

  it('asks for the address of the next channel once the tile is free, so that a lock closed meanwhile holds', async () => {
    let finish!: () => void;
    invoke.mockImplementation(async (name) => (name === 'tile_play' ? new Promise<void>((done) => (finish = done)) : null));
    multiview.place(0, { x: 10, y: 20, w: 400, h: 225, radius: 12 });
    await vi.waitFor(() => expect(finish).toBeDefined());
    library.pinHash = 'x';
    library.unlocked = true;
    library.lockedGroups.add('news');
    try {
      const assigning = multiview.assign(0, store.lineup.find((c) => c.channel.name === 'CNews')!);
      await new Promise((done) => setTimeout(done));
      library.unlocked = false;
      finish();
      await assigning;
      expect(invoke.mock.calls.filter(([name]) => name === 'tile_play')).toHaveLength(1);
      expect(multiview.tiles[0].error).toContain('locked');
    } finally {
      library.pinHash = null;
      library.lockedGroups.clear();
    }
  });

  it('shares opening across rapid clicks and cancels pending channel digits', async () => {
    await multiview.close();
    invoke.mockClear();
    dial.type('3', vi.fn());
    await Promise.all([multiview.show(), multiview.show()]);
    expect(dial.digits).toBe('');
    expect(invoke.mock.calls.filter(([name]) => name === 'tiles_mode')).toHaveLength(1);
    await multiview.close();
    expect(player.current?.item?.id).toBe(store.lineup[0].id);
  });

  it('moves a tile to the correct physical pixels after changing displays', async () => {
    const rect = { x: 5, y: 10, w: 400, h: 225, radius: 12 };
    multiview.place(0, rect);
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('tile_play', expect.anything()));
    vi.stubGlobal('devicePixelRatio', 2);
    multiview.place(0, { ...rect });
    expect(invoke).toHaveBeenCalledWith('tile_rect', { index: 0, rect: [10, 20, 800, 450] });
  });

  it('resumes the original Live channel even after changing the tile', async () => {
    await multiview.assign(0, store.lineup[1]);
    await multiview.close();
    expect(player.current?.item?.id).toBe(store.lineup[0].id);
    expect(invoke).toHaveBeenCalledWith('mpv_play', expect.objectContaining({ url: 'test:0' }));
  });

  it('only mounts Live once its surface is visible and places it again even at the same size', async () => {
    const rect = { x: 10, y: 20, w: 800, h: 450, radius: 10 };
    hole.set(null, rect);
    invoke.mockClear();
    const closing = multiview.close();
    const openingTooSoon = !multiview.open;
    await closing;
    hole.set(null, rect);
    expect(openingTooSoon).toBe(false);
    expect(invoke).toHaveBeenCalledWith('video_place', { rect: [10, 20, 800, 450] });
    const commands = invoke.mock.calls.map(([name]) => name);
    expect(commands.indexOf('tiles_mode')).toBeLessThan(commands.indexOf('mpv_play'));
  });

  it('does not replace a channel selected while the return stream was being resolved', async () => {
    const first = store.lineup[0];
    const original = await store.playable(first);
    let resolve!: (p: typeof original) => void;
    const pending = new Promise<typeof original>((done) => (resolve = done));
    const lookup = vi.spyOn(store, 'playable').mockReturnValueOnce(pending);
    const closing = multiview.close();
    await vi.waitFor(() => expect(lookup).toHaveBeenCalled());
    await store.tune(store.lineup[1]);
    resolve(original);
    await closing;
    expect(player.current?.item?.id).toBe(store.lineup[1].id);
  });

  it.each(['sync', 'replace'] as const)('does not resume Live when switching playback (%s)', async (reason) => {
    await multiview.close(reason);
    expect(player.current).toBeNull();
  });

  it('sends the next channel to the tile clicked, else an empty one, else the one heard', async () => {
    const [france, news] = store.lineup;
    const assign = vi.spyOn(multiview, 'assign').mockResolvedValue(undefined);
    const free = multiview.shown.find((i) => !multiview.tiles[i].item)!;
    const full = multiview.shown.find((i) => multiview.tiles[i].item)!;
    multiview.pick(news);
    expect(assign).toHaveBeenLastCalledWith(free, news);
    multiview.aim(full);
    expect(multiview.active).toBe(full);
    expect(multiview.target).toBe(full);
    multiview.pick(news);
    expect(assign).toHaveBeenLastCalledWith(full, news);
    expect(multiview.target).toBe(free);
    for (const tile of multiview.tiles) tile.item = france;
    expect(multiview.target).toBe(multiview.active);
  });

  it('names the row of a feed and what a source brought', () => {
    const row = store.lineup[0];
    expect(store.rowOf({ ...row, channel: { ...row.channel, name: 'France 3 SD' } }).channel.name).toBe('France 3');
    const stray = { ...row, id: 'elsewhere' };
    expect(store.rowOf(stray)).toBe(stray);
    const lists = (channels: number, movies: number, series: number) =>
      ({ channels: Array(channels).fill({ name: 'x' }), movies: Array(movies).fill({}), series: Array(series).fill({}) }) as unknown as Catalog;
    const shown = (catalog?: Catalog) => {
      store.catalogs = catalog ? { ...store.catalogs, x: catalog } : store.catalogs;
      return store.contents('x');
    };
    expect(shown()).toBe('0 channels');
    expect(shown(lists(0, 2, 1))).toBe('2 movies · 1 series');
    expect(shown(lists(1, 0, 0))).toBe('1 channel');
  });
});
