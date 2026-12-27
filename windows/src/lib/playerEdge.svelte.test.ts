import { flushSync } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(async (): Promise<unknown> => null), listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true }) }));

import { player } from './player.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const property = (name: string, value: unknown) => receive({ payload: { event: 'property', name, value } });

afterEach(() => player.stop());

it('tells what already shows live that the picture is behind it, and no more once the stream stopped', () => {
  let shown: number | undefined;
  const done = $effect.root(() => {
    $effect(() => void (shown = player.behind));
  });
  player.play({ id: 'live', live: true, url: 'test:live', title: 'Live', subtitle: '' });
  player.leaveLive();
  property('demuxer-cache-time', 30);
  property('time-pos', 20);
  flushSync();
  expect(shown).toBe(0);
  receive({ payload: { event: 'playback-restart' } });
  flushSync();
  expect(shown).toBeGreaterThan(3);
  player.current!.transferred = true;
  receive({ payload: { event: 'end-file', reason: 'error', error: 'gone' } });
  flushSync();
  expect(player.stopped).toBe(true);
  expect(shown).toBe(0);
  done();
});

it('stays behind live by what was paused while the cache grows a segment at a time', () => {
  player.play({ id: 'segments', live: true, url: 'test:segments', title: 'Live', subtitle: '' });
  receive({ payload: { event: 'playback-restart' } });
  property('time-pos', 10);
  property('demuxer-cache-time', 20);
  property('time-pos', 16);
  property('demuxer-cache-time', 26);
  expect(player.behind).toBe(0);
  property('pause', true);
  property('demuxer-cache-time', 32);
  expect(player.behind).toBe(6);
  property('pause', false);
  for (const time of [17, 18, 19, 20, 21, 22]) {
    property('time-pos', time);
    expect(player.behind).toBe(6);
  }
  property('time-pos', 12);
  expect(player.behind).toBe(10);
  player.goLive();
  expect(player.behind).toBe(0);
});
