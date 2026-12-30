import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Catalog, ProviderInfo, Source } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { prefs } from './prefs';
import { accountOf, dressed, optionsOf, withOptions } from './sourceOptions';
import { store } from './store.svelte';

const channel = { id: 'c', name: 'One', number: 1, group: null, logo: null, epgId: 'one', stream: 'http://panel.invalid/live/1.ts', headers: {} };
const listed = { channels: [channel], movies: [], series: [], epgUrl: 'http://panel.invalid/guide' } as unknown as Catalog;
const panel = (id: string, server = 'http://panel.invalid/'): Source => ({ id, name: id, provider: 'xtream', config: { server, username: 'viewer', password: 'word' } });
const askedFor = (id: string) => calls('catalog').filter((args) => (args as { source: Source }).source.id === id);
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

beforeEach(() => {
  invoke.mockClear();
  invoke.mockImplementation(async (command) => (command === 'catalog' ? listed : command === 'guide' ? {} : null));
  store.providers = [{ id: 'xtream', name: 'Xtream', fields: [], presets: [] } as unknown as ProviderInfo];
  store.sources = [];
  store.off = [];
  store.catalogs = {};
  store.errors = {};
});
afterEach(() => {
  for (const source of store.saved) store.remove(source);
  store.sourcesError = null;
});

it('keeps a source that is turned off, asks nothing of it, and shows what it had once it is on again', async () => {
  const [one, two] = [panel('one'), panel('two', 'http://other.invalid/')];
  const kept = new Map<string, string | null>();
  const get = vi.spyOn(prefs, 'get').mockImplementation((key) => kept.get(key) ?? null);
  const set = vi.spyOn(prefs, 'set').mockImplementation((key, value) => void kept.set(key, value));
  try {
    store.sources = [one, two];
    await store.refresh(one);
    await vi.waitFor(() => expect(calls('guide')).toHaveLength(1));
    expect(store.updated('one')).toBeGreaterThan(0);
    store.setActive('one');
    invoke.mockClear();

    store.turnOff(one);
    expect(store.sources).toEqual([two]);
    expect(store.catalogs.one).toBeUndefined();
    expect(store.activeSource).toBeNull();
    expect(calls('source_rest')).toEqual([{ id: 'one' }]);
    expect(calls('cache_drop')).toEqual([]);
    await vi.waitFor(() => expect(calls('sources_save')).toEqual([{ sources: [two, { ...one, disabled: true }] }]));
    store.refreshStale();
    store.retryDue();
    expect(askedFor('one')).toEqual([]);

    invoke.mockClear();
    invoke.mockImplementation(async (command) => (command === 'catalog_cached' ? listed : command === 'cached_at' ? [Infinity, Infinity] : command === 'guide_cached' ? {} : null));
    await store.turnOn(store.off[0]);
    expect(store.sources).toEqual([two, one]);
    expect(store.off).toEqual([]);
    expect(store.catalogs.one.channels).toHaveLength(1);
    expect(askedFor('one'), 'its list is still in date').toEqual([]);
  } finally {
    get.mockRestore();
    set.mockRestore();
  }
});

it('says why a source turned on again is left alone', async () => {
  const one = panel('one');
  store.sources = [one];
  invoke.mockImplementation(async (command) => {
    if (command === 'catalog') throw { message: 'The server answered 403.', provider: { kind: 'refused', status: 403 } };
    return null;
  });
  await store.refresh(one);
  store.turnOff(one);
  expect(store.errors.one).toBeUndefined();
  invoke.mockClear();
  await store.turnOn(store.off[0]);
  expect(store.errors.one).toBe('The server answered 403.');
  expect(calls('catalog')).toEqual([]);
});

it('launches with the sources that are off out of the way, and saves them with the others', async () => {
  const [one, two] = [{ ...panel('one'), disabled: true }, panel('two')];
  vi.useFakeTimers();
  try {
    invoke.mockImplementation(async (command) => (command === 'sources_load' ? [one, two] : command === 'providers' ? store.providers : command === 'catalog' ? listed : null));
    await store.init();
    expect([store.sources, store.off]).toEqual([[two], [one]]);
    invoke.mockClear();
    await store.importSources([panel('three')]);
    expect(calls('sources_save')).toEqual([{ sources: [two, one, panel('three')] }]);
    await store.editSource(store.sources[0], 'Renamed', {});
    expect((calls('sources_save')[1] as { sources: Source[] }).sources.map((s) => s.id)).toEqual(['two', 'three', 'one']);
    store.remove(store.off[0]);
    expect(store.saved.map((s) => s.id)).toEqual(['two', 'three']);
  } finally {
    vi.useRealTimers();
  }
});

it('changes the options of a source without losing its list', async () => {
  const one = panel('one');
  store.sources = [one];
  store.catalogs = { one: listed };
  await store.editSource(one, 'one', {}, { agent: ' Set-top/1.0 ', liveOnly: true });
  const [saved] = store.sources;
  expect(optionsOf(saved)).toEqual({ agent: 'Set-top/1.0', liveOnly: true });
  expect(saved.cacheRevision).toBeUndefined();
  expect(calls('cache_drop')).toEqual([]);
  expect(calls('catalog')).toEqual([expect.objectContaining({ source: saved })]);
  await vi.waitFor(() => expect(calls('guide')).toEqual([expect.objectContaining({ agent: 'Set-top/1.0' })]));
  const { headers } = await store.playback(saved, channel);
  expect(headers).toEqual({ 'User-Agent': 'Set-top/1.0' });
  await store.editSource(saved, 'one', {});
  expect(optionsOf(store.sources[0]).agent, 'a form that knows nothing of them keeps them').toBe('Set-top/1.0');
  await store.editSource(store.sources[0], 'one', {}, { agent: '', liveOnly: false });
  expect(store.sources[0].config).toEqual(one.config);
});

it('takes a plain name only, and leaves a stream the one it came with', () => {
  const { config } = panel('one');
  const off = { agent: '', liveOnly: false };
  for (const agent of ['two\nlines', 'télé', 'x'.repeat(513)]) expect(() => withOptions('xtream', config, { ...off, agent })).toThrow();
  expect(withOptions('m3u', {}, { agent: 'A', liveOnly: true })).toEqual({ 'nightglass.user_agent': 'A' });
  expect(withOptions('plugin', {}, { agent: 'A', liveOnly: true })).toEqual({});
  const source = { ...panel('one'), config: withOptions('xtream', config, { ...off, agent: 'A' }) };
  expect(dressed(source, { 'user-agent': 'Own' })).toEqual({ 'user-agent': 'Own' });
  expect(dressed(panel('one'), { Referer: 'r' })).toEqual({ Referer: 'r' });
});

it('recognises one account saved at two addresses', () => {
  const m3u = (url: string): Source => ({ id: url, name: url, provider: 'm3u', config: { url } });
  const at = (host: string, password = 'p') => m3u(`http://${host}/get.php?username=u&password=${password}&type=m3u`);
  expect(accountOf(at('a.invalid'))).toBe(accountOf(at('b.invalid')));
  expect(accountOf(at('a.invalid'))).not.toBe(accountOf(at('a.invalid', 'q')));
  expect(accountOf(m3u('http://a.invalid/list.m3u'))).not.toBe(accountOf(m3u('http://b.invalid/list.m3u')));
  expect(accountOf({ ...at('a.invalid'), provider: 'plugin' })).toBeNull();
  const mac = (mac: string): Source => ({ id: mac, name: mac, provider: 'stalker', config: { portal: 'http://a.invalid', mac } });
  expect(accountOf(mac('00:1A:79:AA:BB:CC'))).toBe(accountOf(mac('00:1a:79:aa:bb:cc')));

  const [one, two] = [panel('one'), panel('two', 'http://other.invalid/')];
  store.sources = [one];
  store.off = [{ ...two, disabled: true }];
  expect(store.twin(one)?.disabled).toBe(true);
  expect(store.twin(store.off[0])).toBe(one);
  store.off = [];
  expect(store.twin(one)).toBeUndefined();
});

