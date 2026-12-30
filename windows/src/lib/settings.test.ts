import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  android: false, invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null), ask: vi.fn(), open: vi.fn(), save: vi.fn(), notify: vi.fn(), reload: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: mocks.invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: mocks.ask, open: mocks.open, save: mocks.save }));
vi.mock('./i18n.svelte', async (importOriginal) => ({
  ...await importOriginal<typeof import('./i18n.svelte')>(),
  get ANDROID() { return mocks.android; },
}));

import { i18n } from './i18n.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { exportReport, exportSettings, importSettings } from './settings';

const source = { id: 'test', name: 'Panel', provider: 'xtream', config: {} };
const fallback = '/inbox/nightglass-settings.json';
const inbox = { dir: '/inbox', picker: false, savePicker: false, settingsFile: true };
const preview = { id: 'preview', sources: 1, plugins: ['test.wasm'] };
const setItem = vi.fn();

describe('settings backups', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    mocks.android = false;
    i18n.set('en');
    vi.spyOn(player, 'notify').mockImplementation(mocks.notify);
    vi.stubGlobal('localStorage', { length: 0, getItem: () => null, setItem, removeItem: vi.fn() });
    vi.stubGlobal('location', { reload: mocks.reload });
    store.loadingSources = false;
    store.sourcesError = null;
    store.sources = [source];
    mocks.ask.mockResolvedValue(true);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('exports the current sources on desktop even with no WebView preferences', async () => {
    mocks.save.mockResolvedValue('/backup.json');
    mocks.invoke.mockResolvedValue({ sources: 1, plugins: 2 });
    await exportSettings();
    expect(mocks.invoke).toHaveBeenCalledWith('settings_export', { path: '/backup.json', sources: [source], prefs: {} });
    expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('1 source(s) · 2 plugin(s)'), expect.any(Number));
  });

  it.each([true, false])('only exports without unreadable plugins after confirmation (%s)', async (confirm) => {
    mocks.save.mockResolvedValue('/backup.json');
    mocks.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(confirm);
    mocks.invoke.mockResolvedValueOnce({ pluginError: 'Invalid plugin in settings.' }).mockResolvedValueOnce({ sources: 1, plugins: 0 });
    await exportSettings();
    expect(mocks.ask).toHaveBeenLastCalledWith(expect.stringContaining('without plugins'), expect.objectContaining({ kind: 'warning' }));
    expect(mocks.invoke).toHaveBeenCalledTimes(confirm ? 2 : 1);
    if (confirm) {
      expect(mocks.invoke).toHaveBeenLastCalledWith('settings_export', { path: '/backup.json', sources: [source], prefs: {}, skipPlugins: true });
      expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('1 source(s) · 0 plugin(s)'), expect.any(Number));
    } else expect(mocks.notify).not.toHaveBeenCalled();
  });

  it('checks create-document support separately from opening files and confirms the TV fallback', async () => {
    mocks.android = true;
    mocks.invoke.mockResolvedValueOnce({ ...inbox, picker: true }).mockResolvedValueOnce({ sources: 1, plugins: 1 });
    await exportSettings();
    expect(mocks.ask).toHaveBeenCalledWith(expect.stringContaining(fallback), expect.objectContaining({ kind: 'warning' }));
    expect(mocks.save).not.toHaveBeenCalled();
    expect(mocks.invoke).toHaveBeenCalledWith('settings_export', { path: fallback, sources: [source], prefs: {} });
  });

  it('passes through Android document URIs and excludes local consent flags', async () => {
    const keys = ['language', 'nearby', 'imdbRatings', 'onlineSubtitles', 'movedAway'];
    vi.stubGlobal('localStorage', { length: keys.length, key: (i: number) => keys[i], getItem: () => 'fr' });
    mocks.android = true;
    mocks.invoke.mockResolvedValueOnce({ savePicker: true }).mockResolvedValueOnce({ sources: 1, plugins: 0 });
    mocks.save.mockResolvedValue('content://documents/123');
    await exportSettings();
    expect(mocks.invoke).toHaveBeenCalledWith('settings_export', { path: 'content://documents/123', sources: [source], prefs: { language: 'fr' } });
  });

  it('saves a connection report where the viewer chooses, or in the app folder of a TV without a picker', async () => {
    mocks.save.mockResolvedValueOnce('/report.txt').mockResolvedValueOnce(null);
    await exportReport();
    await exportReport();
    expect(mocks.invoke.mock.calls).toEqual([['connection_report', { path: '/report.txt' }]]);
    mocks.android = true;
    mocks.invoke.mockResolvedValueOnce(inbox);
    await exportReport();
    expect(mocks.invoke).toHaveBeenLastCalledWith('connection_report', { path: '/inbox/nightglass-connection-report.txt' });
    expect(mocks.notify).toHaveBeenLastCalledWith(expect.stringContaining('/inbox/'), expect.any(Number));
  });

  it('never writes after cancellation or an unreadable source store', async () => {
    mocks.android = true;
    mocks.invoke.mockResolvedValue(inbox);
    mocks.ask.mockResolvedValue(false);
    await exportSettings();
    expect(mocks.invoke).toHaveBeenCalledTimes(1);
    store.sourcesError = 'locked';
    await exportSettings();
    expect(mocks.invoke).toHaveBeenCalledTimes(1);
    expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('could not be read'), expect.any(Number));
  });

  it('discards a cancelled preview without installing plugins or changing sources', async () => {
    mocks.open.mockResolvedValue('/backup.json');
    mocks.invoke.mockResolvedValueOnce(preview);
    mocks.ask.mockResolvedValue(false);
    await importSettings();
    expect(mocks.invoke).toHaveBeenLastCalledWith('settings_finish', { id: 'preview', choice: 'cancel' });
    expect(mocks.reload).not.toHaveBeenCalled();
  });

  it.each([true, false])('requires a separate decision about executable plugins (%s)', async (install) => {
    mocks.android = true;
    const updated = { ...source, name: 'Restored' };
    mocks.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(true).mockResolvedValueOnce(install);
    mocks.invoke.mockResolvedValueOnce(inbox).mockResolvedValueOnce(preview)
      .mockResolvedValueOnce([[updated], { language: 'fr', nearby: '1', imdbRatings: 'true', onlineSubtitles: 'true' }, install ? ['test'] : []]);
    await importSettings();
    expect(mocks.invoke).toHaveBeenCalledWith('settings_import', { path: fallback });
    expect(mocks.ask).toHaveBeenLastCalledWith(expect.stringContaining('test.wasm'), expect.objectContaining({ kind: 'warning' }));
    expect(mocks.invoke).toHaveBeenCalledWith('settings_finish', { id: preview.id, choice: install ? 'withPlugins' : 'settings' });
    expect(mocks.invoke).toHaveBeenCalledWith('sources_save', { sources: [updated] });
    expect(setItem.mock.calls).toEqual([['language', 'fr']]);
    expect(mocks.reload).toHaveBeenCalledOnce();
  });

  it('rolls back earlier preferences and leaves sources untouched if a later write fails', async () => {
    const saved = new Map([['language', 'en']]);
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => saved.get(key) ?? null,
      setItem: (key: string, value: string) => {
        if (key === 'volume') throw Error('Quota exceeded');
        saved.set(key, value);
      },
    });
    mocks.open.mockResolvedValue('/backup.json');
    mocks.invoke.mockResolvedValueOnce({ ...preview, plugins: [] })
      .mockResolvedValueOnce([[{ ...source, name: 'Change' }], { language: 'fr', volume: '70' }, []]);
    await importSettings();
    expect(saved.get('language')).toBe('en');
    expect(store.sources).toEqual([source]);
    expect(mocks.invoke.mock.calls.map(([cmd]) => cmd)).not.toContain('sources_save');
    expect(mocks.reload).not.toHaveBeenCalled();
    expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('Quota exceeded'), expect.any(Number));
  });

  it('removes new preferences and refreshes successfully installed providers if saving sources fails', async () => {
    const changed = vi.spyOn(store, 'pluginsChanged').mockResolvedValue();
    mocks.open.mockResolvedValue('/backup.json');
    mocks.invoke.mockResolvedValueOnce(preview)
      .mockResolvedValueOnce([[{ ...source, name: 'Change' }], { language: 'fr' }, ['test']]).mockRejectedValueOnce('No space');
    await importSettings();
    expect(localStorage.removeItem).toHaveBeenCalledWith('language');
    expect(store.sources).toEqual([source]);
    expect(changed).toHaveBeenCalledWith(new Set(['test']));
    expect(mocks.reload).not.toHaveBeenCalled();
    expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('Plugins installed. Settings import failed: No space'), expect.any(Number));
  });

  it('does not reload or change the current sources if saving fails', async () => {
    mocks.open.mockResolvedValue('/backup.json');
    mocks.invoke.mockResolvedValueOnce({ ...preview, plugins: [] })
      .mockResolvedValueOnce([[{ ...source, name: 'Change' }], null, []]).mockRejectedValueOnce('No space');
    await importSettings();
    expect(store.sources).toEqual([source]);
    expect(mocks.reload).not.toHaveBeenCalled();
    expect(mocks.notify).toHaveBeenCalledWith(expect.stringContaining('No space'), expect.any(Number));
  });
});
