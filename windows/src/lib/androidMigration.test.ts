import { afterEach, expect, it, vi } from 'vitest';
import { androidMigration } from './androidMigration';

const { invoke, ask, message } = vi.hoisted(() => ({ invoke: vi.fn(), ask: vi.fn(), message: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask, message }));

afterEach(() => {
  vi.resetAllMocks();
  vi.unstubAllGlobals();
});

it('prepares portable preferences on the old installation', async () => {
  vi.stubGlobal('localStorage', { nearby: '1', movedAway: '1', language: 'fr' });
  invoke.mockResolvedValueOnce({ legacy: true });
  expect(await androidMigration()).toBe(false);
  expect(invoke).toHaveBeenLastCalledWith('android_migration', { operation: 'prepare', prefs: '{"language":"fr"}' });
  expect(ask).not.toHaveBeenCalled();
});

it('leaves normal startups and declined transfers alone', async () => {
  invoke.mockResolvedValueOnce({}).mockResolvedValueOnce({ available: true });
  expect(await androidMigration()).toBe(false);
  expect(ask).not.toHaveBeenCalled();
  ask.mockResolvedValue(false);
  expect(await androidMigration()).toBe(false);
  expect(invoke.mock.calls.map(([, args]) => args.operation)).toEqual(['status', 'status', 'skip']);
});

it('copies only missing preferences, reloads plugins and requests one page reload', async () => {
  const setItem = vi.fn();
  vi.stubGlobal('localStorage', { getItem: (key: string) => key === 'language' ? 'fr' : null, setItem });
  ask.mockResolvedValue(true);
  invoke.mockResolvedValueOnce({ available: true }).mockResolvedValueOnce({ prefs: '{"language":"en","nearby":"1","favorites":"[]"}' });
  expect(await androidMigration()).toBe(true);
  expect(setItem.mock.calls).toEqual([['favorites', '[]']]);
  expect(invoke.mock.calls.map(([cmd, args]) => args?.operation ?? cmd)).toEqual(['status', 'copy', 'plugins_reload', 'finish']);
});

it('allows unfinished preferences to be retried after a failed transfer', async () => {
  invoke.mockResolvedValueOnce({ prefs: 'bad' }).mockResolvedValueOnce({ prefs: '{}' });
  expect(await androidMigration()).toBe(false);
  expect(message).toHaveBeenCalledOnce();
  expect(await androidMigration()).toBe(true);
  expect(ask).not.toHaveBeenCalled();
});
