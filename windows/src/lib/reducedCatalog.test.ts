import { expect, it, vi } from 'vitest';
import type { Catalog } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));
vi.mock('./platform', () => ({ ANDROID: true, IOS: false, MOBILE: true }));

import { store } from './store.svelte';

it('says the small list may have hidden the channels of an Xtream source, not of another kind or one that failed', () => {
  const none = { channels: [], movies: [], series: [] } as unknown as Catalog;
  const source = (provider: string) => [{ id: 's', name: 'Test', provider, config: {} }];
  store.loadingSources = false;
  store.sources = source('xtream');
  store.catalogs = { s: none };
  expect(store.filteredOut).toBe(true);
  store.errors = { s: 'offline' };
  expect(store.filteredOut).toBe(false);
  store.errors = {};
  store.sources = source('m3u');
  expect(store.filteredOut).toBe(false);
  store.sources = source('xtream');
  store.setReduced(false);
  expect(store.filteredOut).toBe(false);
});

it('asks for the other list at once, however fresh the one shown, unless the provider refused', async () => {
  const listed = { channels: [], movies: [], series: [] };
  invoke.mockImplementation(async (command) => (command === 'catalog' ? listed : null));
  const panel = { id: 'panel', name: 'Test', provider: 'xtream', config: {} };
  const asked = () => invoke.mock.calls.filter(([command]) => command === 'catalog').map(([, args]) => (args as { reduced: boolean }).reduced);
  store.sources = [panel];
  await store.refresh(panel);
  invoke.mockClear();
  store.setReduced(true);
  await vi.waitFor(() => expect(asked()).toEqual([true]));
  await vi.waitFor(() => expect(store.loading.size).toBe(0));
  invoke.mockImplementation(async () => { throw { message: 'The server answered 403.', provider: { kind: 'refused', status: 403 } }; });
  await store.refresh(panel);
  invoke.mockClear();
  store.setReduced(false);
  await Promise.resolve();
  expect(asked()).toEqual([]);
  store.remove(panel);
});

it('asks again for a list and a guide of the other choice that are still on their way', async () => {
  const panel = { id: 'slow', name: 'Test', provider: 'xtream', config: {} };
  const channel = (id: string) => ({ id, name: id, epgId: id, stream: `test:${id}` });
  const lists = { true: ['small'], false: ['small', 'big'] };
  const guides: string[][] = [];
  const answers: (() => void)[] = [];
  invoke.mockImplementation(async (command, args) => {
    if (command === 'catalog') return { channels: lists[`${(args as { reduced: boolean }).reduced}`].map(channel), movies: [], series: [], epgUrl: 'http://test.invalid/guide' };
    if (command !== 'guide') return null;
    guides.push((args as { keys: string[] }).keys);
    return new Promise((resolve) => answers.push(() => resolve({})));
  });
  store.reduced = true;
  store.sources = [panel];
  await store.refresh(panel);
  await vi.waitFor(() => expect(guides).toEqual([['small']]));
  store.setReduced(false);
  answers[0]();
  await vi.waitFor(() => expect(guides).toEqual([['small'], ['small', 'big']]));
  answers[1]();

  await store.refresh(panel);
  invoke.mockClear();
  void store.refresh(panel);
  store.setReduced(true);
  await vi.waitFor(() => expect(store.catalogs.slow.channels).toHaveLength(1));
  expect(invoke.mock.calls.filter(([command]) => command === 'catalog')).toHaveLength(2);
  store.remove(panel);
});

it('counts no channel but every title of a source whose channels the small list hides', () => {
  const none = { channels: [], movies: [], series: [], titles: { movies: [['EN', 3], ['NETFLIX', 2]], series: [] } } as unknown as Catalog;
  store.sources = [{ id: 'other', name: 'Test', provider: 'xtream', config: {} }];
  store.catalogs = { other: none };
  store.reduced = true;
  expect(store.emptied('other')).toBe(true);
  expect(store.filteredOut).toBe(true);
  expect(store.contents('other')).toBe('0 channels · 5 movies');
  store.loading.add('other');
  expect(store.emptied('other')).toBe(false);
  store.loading.clear();
  store.setReduced(false);
  expect(store.contents('other')).toBe('5 movies');
});

it('keeps one of the titles and channels a source lists twice', async () => {
  const twice = (id: string) => [{ id, name: 'First' }, { id, name: 'Second' }];
  invoke.mockImplementation(async (command) =>
    command === 'catalog' ? { channels: twice('/c'), movies: twice('/m'), series: twice('/s') } : null,
  );
  await store.connect({ id: 'twice', name: 'Twice', provider: 'xtream', config: {} }, () => true);
  const { channels, movies, series } = store.catalogs.twice;
  for (const list of [channels, movies, series]) expect(list.map((x) => (x as { name: string }).name)).toEqual(['First']);
});
