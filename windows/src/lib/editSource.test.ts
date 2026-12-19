import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, ProviderInfo, Source } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { store } from './store.svelte';

const provider = {
  id: 'xtream', name: 'Xtream', fields: [
    { key: 'server', kind: 'url', required: true },
    { key: 'password', kind: 'secret', required: true },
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
    const updated = { ...original, name: 'Updated', config: { server: 'https://example.test/', password: fields.password, retained: 'yes' } };
    expect(invoke.mock.calls.map(([command]) => command)).toEqual(['parse_location', 'sources_save', 'cache_drop', 'catalog']);
    expect(invoke).toHaveBeenCalledWith('sources_save', { sources: [updated, second] });
    expect(invoke).toHaveBeenCalledWith('catalog', expect.objectContaining({ source: updated }));
    expect(store.sources).toEqual([updated, second]);
    expect(store.activeSource).toBe(original.id);
  });

  it('leaves the account and cached catalogue intact on invalid input or failed persistence', async () => {
    await expect(store.editSource(original, 'Test', { ...input(), password: '' })).rejects.toThrow();
    invoke.mockRejectedValueOnce('Invalid URL');
    await expect(store.editSource(original, 'Test', input())).rejects.toThrow();
    invoke.mockResolvedValueOnce('https://example.test/').mockRejectedValueOnce('Write failed');
    await expect(store.editSource(original, 'Test', input())).rejects.toThrow();
    expect(store.sources[0]).toBe(original);
    expect(store.catalogs.first).toBe(empty);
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
