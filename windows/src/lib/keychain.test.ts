import { afterEach, expect, it, vi } from 'vitest';
import { i18n } from './i18n.svelte';
import { prepareKeychain } from './keychain';

const { invoke, ask } = vi.hoisted(() => ({ invoke: vi.fn(), ask: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask }));

afterEach(() => {
  vi.resetAllMocks();
  i18n.set('auto');
});

it('starts quietly when the key is readable or there is no entry', async () => {
  invoke.mockResolvedValueOnce(null);
  expect(await prepareKeychain()).toBe(true);
  expect(invoke).toHaveBeenCalledExactlyOnceWith('keychain_prepare', { interactive: false });
  expect(ask).not.toHaveBeenCalled();
});

it.each(['dev.marcdown.nightglass', 'com.marcdownhq.nightglass'])('waits for consent before macOS can prompt for %s', async (service) => {
  i18n.set('en');
  let consent!: (answer: boolean) => void;
  invoke.mockResolvedValueOnce(service).mockResolvedValueOnce(null);
  ask.mockReturnValueOnce(new Promise<boolean>((resolve) => (consent = resolve)));
  const started = prepareKeychain();
  await vi.waitFor(() => expect(ask).toHaveBeenCalledOnce());
  expect(ask.mock.calls[0][0]).toContain(service);
  expect(ask.mock.calls[0][0]).toContain('after an update');
  expect(invoke).toHaveBeenCalledExactlyOnceWith('keychain_prepare', { interactive: false });
  consent(true);
  expect(await started).toBe(true);
  expect(invoke).toHaveBeenLastCalledWith('keychain_prepare', { interactive: true });
});

it('can quit from the French warning without opening the system dialog', async () => {
  i18n.set('fr');
  invoke.mockResolvedValueOnce('dev.marcdown.nightglass');
  ask.mockResolvedValueOnce(false);
  expect(await prepareKeychain()).toBe(false);
  expect(ask).toHaveBeenCalledWith(expect.stringContaining('«\u00a0Autoriser\u00a0»'), {
    title: 'Accès au trousseau pour Nightglass', kind: 'warning', okLabel: 'Continuer', cancelLabel: 'Quitter Nightglass',
  });
  expect(invoke).toHaveBeenCalledExactlyOnceWith('keychain_prepare', { interactive: false });
});

it('does not request access again after denial unless the viewer retries', async () => {
  i18n.set('en');
  invoke.mockResolvedValueOnce('dev.marcdown.nightglass').mockRejectedValueOnce('denied').mockResolvedValueOnce(null);
  ask.mockResolvedValueOnce(true).mockResolvedValueOnce(true);
  expect(await prepareKeychain()).toBe(true);
  expect(ask).toHaveBeenLastCalledWith(expect.stringContaining('unchanged'), expect.objectContaining({ okLabel: 'Retry' }));
  expect(invoke.mock.calls.map(([, options]) => options.interactive)).toEqual([false, true, true]);
});

it('keeps retries silent when the initial check itself fails', async () => {
  invoke.mockRejectedValueOnce('unavailable').mockRejectedValueOnce('unavailable');
  ask.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
  expect(await prepareKeychain()).toBe(false);
  expect(invoke.mock.calls.map(([, options]) => options.interactive)).toEqual([false, false]);
});
