import { expect, it, vi } from 'vitest';
import type { Channel } from './models';

const invoke = vi.hoisted(() => vi.fn(async (): Promise<unknown> => null));
vi.mock('./platform', () => ({ IOS: true, MOBILE: true, ANDROID: false }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ listen: vi.fn() }) }));

it('resolves even direct iOS channels through Rust so provider headers stay with the relay', async () => {
  const { store } = await import('./store.svelte');
  const source = { id: 'm', name: 'Playlist', provider: 'm3u', config: {} };
  const channel: Channel = {
    id: '1', name: 'One', number: null, group: null, logo: null, epgId: null,
    stream: 'https://media.test/live.m3u8', headers: { Accept: 'application/vnd.apple.mpegurl' },
  };
  const local = { url: 'http://127.0.0.1:1234/sample.m3u8', headers: {} };
  invoke.mockResolvedValue(local);
  expect(await store.playback(source, channel)).toEqual({ ...local, shared: false });
  expect(invoke).toHaveBeenCalledWith('stream_url', { source, channel, shown: null, share: false });
});

it('leaves app updates to the App Store', async () => {
  vi.stubEnv('DEV', false);
  invoke.mockRejectedValueOnce('Command app_updates_enabled not found');
  const { updater } = await import('./updater.svelte');
  await updater.prepare();
  expect(updater.canCheck).toBe(false);
  vi.unstubAllEnvs();
});
