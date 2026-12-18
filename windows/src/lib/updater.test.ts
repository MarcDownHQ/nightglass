import type { Update } from '@tauri-apps/plugin-updater';
import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-updater', () => ({ check: vi.fn() }));

const { updater } = await import('./updater.svelte');

describe('desktop updater', () => {
  afterEach(() => {
    invoke.mockReset();
    updater.available = null;
    updater.progress = null;
    updater.error = null;
  });

  it('relaunches once the new version is installed', async () => {
    const downloadAndInstall = vi.fn(async (onEvent: (e: unknown) => void) => {
      onEvent({ event: 'Started', data: { contentLength: 10 } });
      onEvent({ event: 'Progress', data: { chunkLength: 10 } });
      onEvent({ event: 'Finished' });
    });
    updater.available = { version: '9.9.9', downloadAndInstall } as unknown as Update;
    await updater.install();
    expect(updater.progress).toBe(1);
    expect(invoke).toHaveBeenCalledWith('relaunch');
  });

  it('does not relaunch when the install fails', async () => {
    const downloadAndInstall = vi.fn(async () => {
      throw new Error('signature');
    });
    updater.available = { version: '9.9.9', downloadAndInstall } as unknown as Update;
    await updater.install();
    expect(invoke).not.toHaveBeenCalled();
    expect(updater.error).toBe('Error: signature');
    expect(updater.progress).toBeNull();
  });
});
