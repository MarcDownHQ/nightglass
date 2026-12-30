import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { sourceCacheKey } from './models';
import type { Catalog, MovieItem, ProviderInfo, Source } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { store } from './store.svelte';

const provider = {
  id: 'xtream', name: 'Xtream', fields: [
    { key: 'server', kind: 'url', required: true },
    { key: 'password', label: 'Password', kind: 'secret', required: true },
    { key: 'optional', kind: 'text', required: false },
  ],
} as ProviderInfo;
const original: Source = { id: 'first', provider: provider.id, name: 'Test', config: { optional: 'old', retained: 'yes' } };
const second = { ...original, id: 'second' };
const empty: Catalog = { channels: [], movies: [], series: [], epgUrl: null };
const input = () => ({ server: 'https://example.test', password: crypto.randomUUID(), optional: '' });

describe('editing a saved source', () => {
  beforeEach(() => {
    invoke.mockClear();
    store.sources = [original, second];
    store.activeSource = original.id;
    store.providers = [provider];
    store.catalogs = { first: empty };
    invoke.mockImplementation(async command => {
      if (command === 'parse_location') return 'https://example.test/';
      if (command === 'catalog') return empty;
    });
  });
  afterEach(() => {
    invoke.mockReset();
    store.sourcesError = null;
  });

  it('updates the encrypted list in place and refreshes the same source with the new credentials', async () => {
    const fields = input();
    await store.editSource(original, ' Updated ', fields);
    const updated = { ...original, cacheRevision: expect.any(String), name: 'Updated', config: { server: 'https://example.test/', password: fields.password, retained: 'yes' } };
    expect(invoke.mock.calls.map(([command]) => command)).toEqual(['parse_location', 'sources_save', 'cache_drop', 'catalog']);
    expect(invoke).toHaveBeenCalledWith('sources_save', { sources: [updated, second] });
    expect(invoke).toHaveBeenCalledWith('catalog', expect.objectContaining({ source: updated }));
    expect(store.sources).toEqual([updated, second]);
    expect(store.activeSource).toBe(original.id);
  });

  it('leaves the account and visible catalogue intact on invalid input or failed persistence', async () => {
    await expect(store.editSource(original, 'Test', { ...input(), password: '' })).rejects.toThrow();
    invoke.mockRejectedValueOnce('Invalid URL');
    await expect(store.editSource(original, 'Test', input())).rejects.toThrow();
    invoke.mockImplementation(async command => {
      if (command === 'parse_location') return 'https://example.test/';
      if (command === 'sources_save') throw Error('Write failed');
    });
    await expect(store.editSource(original, 'Test', input())).rejects.toThrow();
    expect(store.sources[0]).toBe(original);
    expect(store.catalogs.first).toBe(empty);
    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain('catalog');
  });

  it('requires a new password before connecting to a different server', async () => {
    const saved = { ...original, config: { ...input(), server: 'https://previous.test/' } };
    store.sources = [saved];
    await expect(store.editSource(saved, 'Test', { server: 'https://example.test' })).rejects.toThrow();
    expect(store.sources[0]).toBe(saved);
    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain('sources_save');
    await store.editSource(saved, 'Test', input());
    expect(store.sources[0].config.server).toBe('https://example.test/');
  });

  it('keeps a masked password for the same origin when the server path changes', async () => {
    const saved = { ...original, config: { ...input(), server: 'https://example.test/old' } };
    store.sources = [saved];
    await store.editSource(saved, 'Test', { server: 'https://example.test' });
    expect(store.sources[0].config.password).toBe(saved.config.password);
  });

  it('separates cached movie metadata when provider IDs are reused', async () => {
    const movie = { id: 'm' } as MovieItem['movie'];
    const listed = { channels: [], movies: [movie], series: [] } as unknown as Catalog;
    let title = 'Before';
    invoke.mockImplementation(async (command) => (command === 'movie_info' ? { title } : command === 'catalog' ? listed : null));
    store.catalogs = { first: listed };
    expect(await store.movieInfo({ source: original, id: 'firstm', movie })).toEqual({ title });
    await store.editSource(original, 'Updated', input());
    title = 'After';
    expect(await store.movieInfo({ source: store.sources[0], id: 'firstm', movie })).toEqual({ title: 'After' });
  });

  it('removes old guide entries and restores overlapping rows from other accounts', async () => {
    const show = { channel: 'tv', title: 'First', start: 100, end: 1000, desc: null };
    const channels = [{ epgId: 'tv', id: '1' }] as Catalog['channels'];
    invoke.mockResolvedValueOnce({ tv: [show] });
    await store.loadGuide(original, 'test:', channels);
    invoke.mockResolvedValueOnce({ tv: [{ ...show, title: 'Second' }] });
    await store.loadGuide(second, 'test:', channels);
    expect(store.guide.tv[0].title).toEqual('First');
    await store.editSource(original, 'Updated', input());
    expect(store.guide.tv.map(p => p.title)).toEqual(['Second']);
  });

  it('keeps the previous offline cache when saving the edited account fails', async () => {
    invoke.mockImplementation(async command => {
      if (command === 'parse_location') return 'https://example.test/';
      if (command === 'sources_save') throw Error('Read-only storage');
    });
    await expect(store.editSource(original, 'Changed', input())).rejects.toThrow();
    expect(store.sources[0]).toBe(original);
    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain('cache_drop');
  });

  it('cannot restore locked files from a previous configuration after an offline edit', async () => {
    invoke.mockImplementation(async (command, args) => {
      if (command === 'parse_location') return 'https://example.test/';
      if (command === 'cache_drop') throw Error('Locked');
      if (command === 'catalog') throw Error('Offline');
      if (command === 'catalog_cached' && sourceCacheKey((args as { source: Source }).source) === original.id) return empty;
    });
    await store.editSource(original, 'Updated', input());
    const saved = store.sources[0];
    const id = sourceCacheKey(saved);
    expect(id).toBe(original.id + '-' + saved.cacheRevision);
    expect(invoke).toHaveBeenCalledWith('cache_drop', { id: original.id });
    await store['restore'](saved);
    expect(invoke).toHaveBeenCalledWith('catalog_cached', { source: saved });
    expect(invoke).toHaveBeenCalledWith('guide_cached', { id });
    expect(store.catalogs.first).toBeUndefined();
    await store.editSource(saved, 'Updated again', input());
    expect(invoke).toHaveBeenCalledWith('cache_drop', { id });
    expect(sourceCacheKey(store.sources[0])).not.toBe(id);
  });

  it('retains the original cache when only the name changes', async () => {
    const saved = { ...original, config: { server: 'https://example.test/', password: crypto.randomUUID() } };
    store.sources = [saved];
    await store.editSource(saved, 'Renamed', { server: saved.config.server });
    expect(sourceCacheKey(store.sources[0])).toBe(original.id);
    expect(store.sources[0].name).toBe('Renamed');
    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain('cache_drop');
  });

  it('discards a late response from the old URL', async () => {
    let finish!: (value: Catalog) => void;
    invoke.mockReturnValueOnce(new Promise<Catalog>(resolve => finish = resolve));
    const previous = store.refresh(original);
    await store.editSource(original, 'Updated', input());
    finish({ ...empty, epgUrl: 'test:old' });
    await previous;
    expect(store.catalogs.first).toEqual(empty);
    expect(store.loading.has(original.id)).toBe(false);
  });

  it('cannot revive an account removed while its URL was being checked', async () => {
    let finish!: (value: string) => void;
    invoke.mockReturnValueOnce(new Promise<string>(resolve => finish = resolve));
    const work = store.editSource(original, 'Updated', input());
    store.remove(original);
    finish('https://example.test/');
    await expect(work).rejects.toThrow();
    expect(store.sources).toEqual([second]);
    expect(invoke.mock.calls.filter(([cmd]) => cmd === 'sources_save')).toEqual([['sources_save', { sources: [second] }]]);
  });
});
