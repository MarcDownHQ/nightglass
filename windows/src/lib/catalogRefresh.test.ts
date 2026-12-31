import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, CatalogProgress, Programme, ProviderInfo, Source } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { library } from './library.svelte';
import { LiveTabs } from './liveTabs.svelte';
import { Searcher } from './searcher.svelte';
import { options } from './options.svelte';
import { player } from './player.svelte';
import { prefs } from './prefs';
import { store } from './store.svelte';

const source = { id: 's', name: 'Test', provider: 'p', config: {} };
function catalog(count = 1): Catalog {
  return {
    movies: [], series: [], epgUrl: null,
    channels: Array.from({ length: count }, (_, i) => ({
      id: String(i), name: 'Station ' + i, number: i + 1, group: null, logo: null, stream: 'test:' + i, headers: {}, epgId: 'guide' + i,
    })),
  };
}

describe('catalogue and guide changes', () => {
  beforeEach(() => {
    store.sources = [source];
    store.catalogs = { s: catalog() };
    store.guide = {};
  });

  afterEach(() => {
    invoke.mockReset();
    vi.useRealTimers();
  });

  it('keeps one of the titles and channels a source lists twice', async () => {
    const twice = (id: string) => [{ id, name: 'First' }, { id, name: 'Second' }];
    invoke.mockImplementation(async (command) =>
      command === 'catalog' ? { channels: twice('/c'), movies: twice('/m'), series: twice('/s') } : null,
    );
    await store.connect({ ...source, id: 'twice' });
    const { channels, movies, series } = store.catalogs.twice;
    for (const list of [channels, movies, series]) expect(list.map((x) => x.name)).toEqual(['First']);
  });

  it('keeps hidden channels out of handoff results even outside the browsing filter', () => {
    const other = { ...source, id: 'other' };
    store.sources = [source, other];
    store.activeSource = other.id;
    store.catalogs = { s: catalog(2) };
    library.hiddenChannels.add('s0');
    try {
      expect(store.channels).toEqual([]);
      expect(store.channelsFrom([source]).map((row) => row.id)).toEqual(['s1']);
    } finally {
      library.hiddenChannels.delete('s0');
      store.activeSource = null;
    }
  });

  it('shows a whole list opened from another page, whatever was typed before', () => {
    store.catalogs = { s: catalog(3) };
    const tabs = new LiveTabs();
    tabs.query = 'Station 2';
    expect(tabs.filtered).toHaveLength(1);
    tabs.open('all');
    expect(tabs.filtered).toHaveLength(3);
  });

  it('counts what a new source brought', () => {
    expect(store.addedMessage('s', catalog(2))).toMatch(/2 channels, 0 movies/);
    expect(store.addedMessage('s', { ...catalog(0), series: [{ id: 'x' }] } as unknown as Catalog)).toBe('Added · 0 movies, 1 series');
  });

  it('discards an old catalogue that finishes after the latest request', async () => {
    let finish!: (c: Catalog) => void;
    invoke.mockReturnValueOnce(new Promise<Catalog>((resolve) => (finish = resolve)));
    const first = store.refresh(source);
    invoke.mockResolvedValueOnce(catalog(2));
    await store.refresh(source);
    finish(catalog(3));
    await first;
    expect(store.channels).toHaveLength(2);
    expect(store.loading.size).toBe(0);
  });

  it('ignores late catalogues and guides when their source has been removed', async () => {
    invoke.mockResolvedValueOnce(catalog(2)).mockResolvedValueOnce({ guide0: [{ title: 'News' }] });
    const refresh = store.refresh(source);
    const guide = store.loadGuide(source, 'test:', store.catalogs.s.channels);
    store.remove(source);
    await Promise.all([refresh, guide]);
    expect(store.catalogs.s).toBeUndefined();
    expect(store.guide).toEqual({});
    expect(store.loading.size).toBe(0);
  });

  it('indexes a new guide for the same query and excludes ended programmes without replay', async () => {
    vi.useFakeTimers();
    const search = new Searcher();
    search.query = 'news';
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits).toHaveLength(0);
    const now = store.now;
    const show: Programme = { channel: 'guide0', title: 'News', start: now - 60, end: now + 30, desc: null };
    store.guide = { guide0: [show] };
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits.map((h) => h.title)).toEqual(['News']);
    store.now = show.end;
    expect(search.hits).toHaveLength(0);
    store.now = now;
    search.close();
  });

  it('offers long results a page at a time, with the count of each', async () => {
    vi.useFakeTimers();
    store.catalogs = { s: catalog(1000) };
    const search = new Searcher();
    search.query = 'station';
    const run = async () => {
      search.watch();
      await vi.runAllTimersAsync();
      return [search.hits.filter((hit) => hit.kind === 'Live').length, search.hits.find((hit) => hit.kind === 'More')?.title];
    };
    expect(await run()).toEqual([12, 'Show 388 more']);
    search.expand('Live');
    expect(await run()).toEqual([400, 'Show 400 more']);
    search.expand('Live');
    expect(await run()).toEqual([800, 'Show all 1,000']);
    search.expand('Live');
    expect(await run()).toEqual([1000, undefined]);
    search.close();
  });
});

describe('installing and loading a provider', () => {
  const provider: ProviderInfo = { id: 'p', name: 'TV', fields: [], presets: [{ label: 'Live', name: 'TV', config: {} }], resolvesStreams: true };
  const event = { completed: 0, total: 2, service: 'First', movies: 0, series: 0 };
  const ids = new Set(['p']);

  function delayed() {
    let report!: (update: CatalogProgress) => void;
    let finish!: (result: Catalog) => void;
    let fail!: (e: Error) => void;
    const result = new Promise<Catalog>((resolve, reject) => {
      finish = resolve;
      fail = reject;
    });
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === 'providers') return [provider];
      if (cmd !== 'catalog') return null;
      report = (args as { progress: { onmessage: typeof report } }).progress.onmessage;
      return result;
    });
    return { send: (msg: CatalogProgress) => report(msg), finish, fail };
  }

  beforeEach(() => {
    store.sources = [];
    store.catalogs = {};
    store.providers = [];
    store.errors = {};
    store.sourcesError = null;
  });

  afterEach(() => {
    invoke.mockReset();
    store.sourcesError = null;
  });

  it('saves one source on install, with channels available while replay services load', async () => {
    const load = delayed();
    await store.pluginsChanged(ids, ids);
    expect(store.sources).toHaveLength(1);
    const saved = store.sources[0];
    expect(saved).toMatchObject({ provider: 'p', name: 'TV', config: {} });
    expect(invoke).toHaveBeenCalledWith('sources_save', { sources: [saved] });
    expect(store.availableProviders).toEqual([]);
    load.send({ ...event, live: catalog(2) });
    expect(store.channels).toHaveLength(2);
    load.send({ ...event, live: null, completed: 1, service: 'Second', movies: 3 });
    expect(store.progress[saved.id]).toMatchObject({ completed: 1, service: 'Second', movies: 3 });
    expect(store.loading.has(saved.id)).toBe(true);
    load.finish(catalog(2));
    await vi.waitFor(() => expect(store.loading.size).toBe(0));
    expect(store.progress[saved.id]).toBeUndefined();
    await store.pluginsChanged(ids, ids);
    expect(store.sources).toEqual([saved]);
    store.remove(saved);
    await store.pluginsChanged(ids);
    expect(store.sources).toEqual([]);
    expect(store.availableProviders).toEqual([provider]);
  });

  it('uses a default stream list once and still offers the form for custom lists', async () => {
    const list = 'https://test.invalid/list';
    const configured = { ...provider, fields: [{ key: 'list', kind: 'url', required: false, default: list }] };
    invoke.mockImplementation(async (cmd) => cmd === 'providers' ? [configured] : cmd === 'catalog' ? catalog() : null);
    await store.pluginsChanged(ids, ids);
    await store.pluginsChanged(ids, ids);
    expect(store.sources).toMatchObject([{ provider: 'p', config: { list } }]);
    expect(store.availableProviders).toEqual([configured]);
    await vi.waitFor(() => expect(store.loading.size).toBe(0));
  });

  it('requires explicit choices and never overwrites an unreadable source list', async () => {
    for (const p of [
      { ...provider, fields: [{ key: 'name', required: false }] },
      { ...provider, fields: [{ key: 'name', required: true, default: 'unknown' }] },
      { ...provider, fields: [{ key: 'token', kind: 'secret', required: false, default: 'unknown' }] },
      { ...provider, presets: [...provider.presets, { name: 'B', config: {} }] },
      { ...provider, presets: [{ name: 'B', config: { key: 'x' } }] },
      provider,
    ]) {
      store.sourcesError = p === provider ? 'locked' : null;
      invoke.mockResolvedValueOnce([p]);
      await store.pluginsChanged(ids, ids);
      expect(store.sources).toEqual([]);
    }
    expect(invoke.mock.calls.map(([cmd]) => cmd)).toEqual(Array(6).fill('providers'));
  });

  it('releases the add form on the first batch and retains channels after a later error', async () => {
    const load = delayed();
    const connected = store.connect(source);
    load.send({ ...event, live: catalog(2) });
    expect((await connected)?.channels).toHaveLength(2);
    load.fail(Error('failed batch'));
    await vi.waitFor(() => expect(store.loading.size).toBe(0));
    expect(store.channels).toHaveLength(2);
    expect(store.errors.s).toContain('failed batch');
    expect(store.progress.s).toBeUndefined();
  });

  it('asks a single-connection account for its guide only once its titles are in', async () => {
    const account = (maxConnections: number) => ({ ...catalog(), epgUrl: 'test:guide', account: { maxConnections } }) as unknown as Catalog;
    const guides = () => invoke.mock.calls.filter(([cmd]) => cmd === 'guide').length;
    store.sources = [source];
    for (const [max, early] of [[1, 0], [2, 1]]) {
      invoke.mockClear();
      const load = delayed();
      const refreshing = store.refresh(source);
      load.send({ ...event, live: account(max) });
      expect(guides()).toBe(early);
      load.finish(account(max));
      await refreshing;
      expect(guides()).toBe(1);
    }
  });

  it('asks at launch only for the list or the guide that is out of date', async () => {
    vi.useFakeTimers();
    const hours = options.refreshHours;
    const listed = { ...catalog(), epgUrl: 'http://test.invalid/guide' };
    const panel = { ...source, provider: 'xtream' };
    let [asking, cached, guide]: [Source, Catalog | null, () => unknown] = [panel, listed, () => ({})];
    let written = [Infinity, Infinity];
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'sources_load') return [asking];
      if (cmd === 'providers') return [];
      if (cmd === 'catalog_cached') return cached;
      if (cmd === 'guide_cached') return {};
      if (cmd === 'cached_at') return written;
      if (cmd === 'guide') return guide();
      return cmd === 'catalog' ? listed : null;
    });
    const launch = async () => {
      store.catalogs = {};
      invoke.mockClear();
      await store.init();
      await vi.advanceTimersByTimeAsync(0);
      return invoke.mock.calls.map(([cmd]) => cmd).filter((cmd) => cmd === 'catalog' || cmd === 'guide');
    };
    const kept = new Map<string, string | null>();
    const get = vi.spyOn(prefs, 'get').mockImplementation((key) => kept.get(key) ?? null);
    const set = vi.spyOn(prefs, 'set').mockImplementation((key, value) => void kept.set(key, value));
    const both = ['catalog', 'guide'];
    try {
      guide = () => Promise.reject({ message: 'The server answered 502.', provider: { kind: 'server', status: 502 } });
      expect(await launch()).toEqual(both);
      expect(await launch()).toEqual([]);
      guide = () => ({});
      vi.setSystemTime(Date.now() + 3_600_000);
      expect(await launch()).toEqual(['guide']);
      expect(await launch()).toEqual([]);
      cached = null;
      expect(await launch()).toEqual(both);
      cached = listed;
      vi.setSystemTime(Date.now() + 13 * 3_600_000);
      expect(await launch()).toEqual(both);
      vi.setSystemTime(Date.now() - 86_400_000);
      expect(await launch()).toEqual(both);
      written = [Date.now() - 86_400_000, Infinity];
      expect(await launch(), 'the last list was never written').toEqual(['catalog']);
      written = [Infinity, Infinity];
      asking = { ...panel, config: { url: 'file:///list.m3u' } };
      expect(await launch()).toEqual(['catalog']);
      asking = source;
      expect(await launch()).toEqual(['catalog']);
      asking = panel;
      options.refreshHours = 0;
      expect(await launch()).toEqual(both);
    } finally {
      options.refreshHours = hours;
      get.mockRestore();
      set.mockRestore();
      vi.useRealTimers();
    }
  });

  it('waits before it downloads again a guide that could not be kept', async () => {
    vi.useFakeTimers();
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'catalog') return { ...catalog(), epgUrl: 'http://test.invalid/guide' };
      if (cmd === 'guide') throw "Can't read the file: no space left";
      return null;
    });
    const guides = () => invoke.mock.calls.filter(([cmd]) => cmd === 'guide').length;
    store.sources = [source];
    try {
      await store.refresh(source);
      await vi.advanceTimersByTimeAsync(5_000);
      store.refreshStale();
      await vi.advanceTimersByTimeAsync(5_000);
      expect(guides()).toBe(1);
      vi.setSystemTime(Date.now() + 3_600_000);
      store.refreshStale();
      await vi.advanceTimersByTimeAsync(5_000);
      expect(guides()).toBe(2);
    } finally {
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('asks again what a title is about once the viewer refreshed its source', async () => {
    const film = { source, movie: { id: 'm', name: 'Film' }, id: 'sm' } as unknown as Parameters<typeof store.movieInfo>[0];
    invoke.mockImplementation(async (cmd) => (cmd === 'catalog' ? { ...catalog(), movies: [film.movie] } : cmd === 'movie_info' ? {} : null));
    const infos = () => invoke.mock.calls.filter(([cmd]) => cmd === 'movie_info').length;
    store.sources = [source];
    await store.refresh(source);
    await store.movieInfo(film);
    await store.refresh(source, true);
    await store.movieInfo(film);
    expect(infos()).toBe(1);
    await store.refresh(source);
    await store.movieInfo(film);
    expect(infos()).toBe(2);
  });

  it('asks again for a guide that failed without its list', async () => {
    vi.useFakeTimers();
    const hours = options.refreshHours;
    let refuse = true;
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'catalog') return { ...catalog(), epgUrl: 'http://test.invalid/guide' };
      if (cmd === 'guide' && refuse) throw { message: 'Connection failed.', provider: { kind: 'network' } };
      return cmd === 'guide' ? {} : null;
    });
    const asked = async (work: () => unknown) => {
      invoke.mockClear();
      work();
      await vi.advanceTimersByTimeAsync(5_000);
      return invoke.mock.calls.map(([cmd]) => cmd).filter((cmd) => cmd === 'catalog' || cmd === 'guide');
    };
    store.sources = [source];
    options.refreshHours = 0;
    try {
      expect(await asked(() => store.refresh(source))).toEqual(['catalog', 'guide']);
      expect(await asked(() => store.retryDue())).toEqual([]);
      (store as unknown as { ready: boolean }).ready = true;
      expect(await asked(() => store.online())).toEqual(['guide']);
      vi.setSystemTime(Date.now() + 3_600_000);
      refuse = false;
      expect(await asked(() => store.retryDue())).toEqual(['guide']);
      expect(await asked(() => store.retryDue())).toEqual([]);
    } finally {
      options.refreshHours = hours;
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('tells that a list waits for the video of its single-connection account', () => {
    const playing = { id: 'x', title: 'X', subtitle: '', url: 'test:x', live: false, source: 's' };
    try {
      player.current = playing;
      expect(store.waits('s')).toBe(false);
      store.catalogs = { s: { ...catalog(), account: { maxConnections: 1 } } as unknown as Catalog };
      expect(store.waits('s')).toBe(true);
      player.current = { ...playing, source: 'other' };
      expect(store.waits('s')).toBe(false);
    } finally {
      player.current = null;
    }
  });

  it('waits longer after each failure, as long as the server asks, and not at all once asked by hand', async () => {
    vi.useFakeTimers();
    try {
      store.sources = [source];
      let answer: unknown = { message: 'The server answered 429.', provider: { kind: 'busy', status: 429, retryAfter: 7_200 } };
      invoke.mockImplementation(async (cmd) => {
        if (cmd === 'catalog') throw answer;
        return null;
      });
      const asked = async (hours: number) => {
        vi.setSystemTime(Date.now() + hours * 3_600_000);
        invoke.mockClear();
        store.refreshStale();
        await vi.advanceTimersByTimeAsync(5_000);
        return invoke.mock.calls.filter(([cmd]) => cmd === 'catalog').length;
      };
      vi.setSystemTime(Date.now() + 86_400_000);
      await store.refresh(source);
      expect(store.errors.s).toBe('The server answered 429.');
      expect(await asked(1.9)).toBe(0);
      answer = { message: 'Connection failed: dns', provider: { kind: 'network' } };
      expect(await asked(0.2)).toBe(1);
      expect(await asked(0.1)).toBe(0);
      expect(store.refused('s')).toBe(false);
      (store as unknown as { ready: boolean }).ready = true;
      store.online();
      await vi.advanceTimersByTimeAsync(5_000);
      expect(await asked(1.3)).toBe(1);
      await store.refresh(source);
      expect(invoke.mock.calls.filter(([cmd]) => cmd === 'catalog')).toHaveLength(2);
    } finally {
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('asks for a guide that was refused again only when the viewer does', async () => {
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'guide') throw { message: 'The server answered 403.', provider: { kind: 'refused', status: 403 } };
      return cmd === 'catalog' ? { ...catalog(), epgUrl: 'test:guide' } : null;
    });
    const guides = async (automatic: boolean) => {
      invoke.mockClear();
      await store.refresh(source, automatic);
      return invoke.mock.calls.filter(([cmd]) => cmd === 'guide').length;
    };
    store.sources = [source];
    try {
      expect(await guides(true)).toBe(1);
      expect(await guides(true)).toBe(0);
      expect(store.refused('s')).toBe(false);
      expect(await guides(false)).toBe(1);
    } finally {
      store.remove(source);
    }
  });

  it.each([
    ['The server answered 403.', '403'],
    ['The server refused the credentials.', 'credentials'],
    [{ message: 'The account is not active: Expired.', provider: { kind: 'inactive' } }, 'not active'],
  ])('never asks a source that refused again by itself, even at the next launch: %s', async (answer, status) => {
    vi.useFakeTimers();
    const kept = new Map<string, string | null>();
    const get = vi.spyOn(prefs, 'get').mockImplementation((key) => kept.get(key) ?? null);
    const set = vi.spyOn(prefs, 'set').mockImplementation((key, value) => void kept.set(key, value));
    let refuse = true;
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'sources_load') return [source];
      if (cmd === 'providers') return [];
      if (cmd !== 'catalog') return null;
      if (refuse) throw answer;
      return catalog();
    });
    const asked = async (work: () => unknown) => {
      invoke.mockClear();
      await work();
      await vi.advanceTimersByTimeAsync(5_000);
      return invoke.mock.calls.filter(([cmd]) => cmd === 'catalog').length;
    };
    const launch = () => {
      store.errors = {};
      return store.init();
    };
    try {
      expect(await asked(launch)).toBe(1);
      vi.setSystemTime(Date.now() + 5 * 86_400_000);
      expect(await asked(launch)).toBe(0);
      expect(store.errors.s).toContain(status);
      expect(store.refused('s')).toBe(true);
      const film = { id: 'f' } as Catalog['movies'][number];
      expect(await asked(() => store.movieInfo({ id: 'sf', source, movie: film } as never).catch(() => {}))).toBe(0);
      refuse = false;
      expect(await asked(() => store.refresh(source))).toBe(1);
      expect(store.refused('s')).toBe(false);
      expect(await asked(launch)).toBe(1);
      expect(JSON.parse(kept.get('refusals')!)).toEqual({});
    } finally {
      get.mockRestore();
      set.mockRestore();
      vi.useRealTimers();
    }
  });

  it('asks again when the time it said comes, even for a list still fresh or never reloaded by itself', async () => {
    vi.useFakeTimers();
    const hours = options.refreshHours;
    try {
      store.sources = [source];
      invoke.mockImplementation(async (cmd) => (cmd === 'catalog' ? catalog() : null));
      await store.refresh(source);
      invoke.mockImplementation(async (cmd) => {
        if (cmd === 'catalog') throw { message: 'The server answered 429.', provider: { kind: 'busy', status: 429, retryAfter: 600 } };
        return null;
      });
      await store.refresh(source);
      invoke.mockClear();
      options.refreshHours = 0;
      store.retryDue();
      await vi.advanceTimersByTimeAsync(590_000);
      expect(invoke).not.toHaveBeenCalledWith('catalog', expect.anything());
      vi.setSystemTime(Date.now() + 11_000);
      store.retryDue();
      await vi.advanceTimersByTimeAsync(5_000);
      expect(invoke).toHaveBeenCalledWith('catalog', expect.objectContaining({ automatic: true }));
    } finally {
      options.refreshHours = hours;
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('asks again when the network is back, even for a list still fresh or never reloaded by itself', async () => {
    vi.useFakeTimers();
    const hours = options.refreshHours;
    try {
      store.sources = [source];
      invoke.mockImplementation(async (cmd) => (cmd === 'catalog' ? catalog() : null));
      await store.refresh(source);
      for (const every of [hours, 0]) {
        options.refreshHours = every;
        invoke.mockImplementation(async (cmd) => {
          if (cmd === 'catalog') throw { message: 'Connection failed: dns', provider: { kind: 'network' } };
          return null;
        });
        await store.refresh(source);
        expect(store.errors.s).toContain('Connection failed');
        invoke.mockClear();
        invoke.mockImplementation(async (cmd) => (cmd === 'catalog' ? catalog() : null));
        (store as unknown as { ready: boolean }).ready = true;
        store.online();
        await vi.advanceTimersByTimeAsync(5_000);
        expect(invoke.mock.calls.filter(([cmd]) => cmd === 'catalog')).toHaveLength(1);
        expect(store.errors.s).toBeUndefined();
      }
    } finally {
      options.refreshHours = hours;
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('leaves a plugin that waits for its viewer alone once an earlier wait is over', async () => {
    vi.useFakeTimers();
    try {
      store.sources = [source];
      let answer: unknown = { message: 'The server answered 503.', provider: { kind: 'server', status: 503 } };
      invoke.mockImplementation(async (cmd) => {
        if (cmd === 'catalog') throw answer;
        return null;
      });
      await store.refresh(source);
      answer = { prompt: { message: 'Open the page' } };
      const due = async () => {
        vi.setSystemTime(Date.now() + 3_600_000);
        invoke.mockClear();
        store.retryDue();
        await vi.advanceTimersByTimeAsync(5_000);
        return invoke.mock.calls.filter(([cmd]) => cmd === 'catalog').length;
      };
      expect(await due()).toBe(1);
      expect(store.prompts.s).toBeTruthy();
      expect(await due()).toBe(0);
    } finally {
      store.remove(source);
      vi.useRealTimers();
    }
  });

  it('asks for an imported source whatever was held against it here', async () => {
    store.sources = [source];
    invoke.mockImplementation(async (cmd) => {
      if (cmd === 'catalog') throw 'The server refused the credentials.';
      return null;
    });
    await store.refresh(source);
    expect(store.refused('s')).toBe(true);
    await store.importSources([{ ...source, config: { username: 'right' } }]);
    expect(store.refused('s')).toBe(false);
    for (const s of [...store.sources]) store.remove(s);
  });

  it('signs in to one source at a time, with a pause after a refusal, and one account at several addresses last', async () => {
    vi.useFakeTimers();
    const at = (id: string, username: string) => ({ ...source, id, config: { username } });
    store.sources = [at('a', 'me'), at('b', 'me'), at('c', 'you')];
    const asked: string[] = [];
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd !== 'catalog') return null;
      asked.push((args as { source: { id: string } }).source.id);
      throw 'The server answered 403.';
    });
    try {
      vi.setSystemTime(Date.now() + 30 * 86_400_000);
      store.refreshStale();
      store.refreshStale();
      await vi.advanceTimersByTimeAsync(2_900);
      expect(asked).toEqual(['a']);
      await vi.advanceTimersByTimeAsync(200);
      expect(asked).toEqual(['a', 'c']);
      await vi.advanceTimersByTimeAsync(3_000);
      expect(asked).toEqual(['a', 'c', 'b']);
      await vi.advanceTimersByTimeAsync(5_000);
      store.refreshStale();
      expect(asked).toHaveLength(3);
    } finally {
      for (const s of [...store.sources]) store.remove(s);
      vi.useRealTimers();
    }
  });

  it('does not replace cached titles during refresh or revive a removed source', async () => {
    const load = delayed();
    store.sources = [source];
    store.catalogs = { s: { ...catalog(), movies: [{ id: 'saved' } as Catalog['movies'][number]] } };
    const refreshing = store.refresh(source);
    load.send({ ...event, live: catalog(2) });
    expect(store.catalogs.s.movies[0].id).toBe('saved');
    store.remove(source);
    load.send({ ...event, live: catalog() });
    load.finish(catalog());
    await refreshing;
    expect(store.catalogs.s).toBeUndefined();
    expect(store.progress.s).toBeUndefined();
  });

  it('keeps abandoned or rejected forms out of the saved sources', async () => {
    const load = delayed();
    const abandoned = store.connect(source, () => false);
    load.send({ ...event, live: catalog() });
    expect(invoke).toHaveBeenCalledWith('source_rest', { id: source.id });
    load.finish(catalog());
    expect(await abandoned).toBeUndefined();
    expect(invoke).toHaveBeenCalledWith('cache_drop', { id: source.id });
    invoke.mockRejectedValueOnce(Error('wrong password'));
    await expect(store.connect(source)).rejects.toThrow('wrong password');
    expect(store.sources).toEqual([]);
  });
});
