import { afterEach, expect, it, vi } from 'vitest';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(async (): Promise<unknown> => null), listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true }) }));

import type { Chapter } from './models';
import { player } from './player.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const property = (name: string, value: unknown) => receive({ payload: { event: 'property', name, value } });
const next = { title: 'S1 E2', play: vi.fn() };

function watch(id: string, duration: number, more: { chapters?: Chapter[]; next?: typeof next } = { next }) {
  player.play({ id, live: false, url: 'test:episode', title: 'Episode', subtitle: '', ...more });
  receive({ payload: { event: 'playback-restart' } });
  property('duration', duration);
}
const offered = (time: number) => {
  property('time-pos', time);
  return !!player.upNext;
};

afterEach(() => {
  player.stop();
  next.play.mockClear();
});

it('offers the next episode over the last minute, and no more after a seek back', () => {
  watch('hour', 3600);
  expect([3539, 3540, 3000].map(offered)).toEqual([false, true, false]);
});

it('waits for a short episode to count as watched', () => {
  watch('short', 300);
  expect([240, 275, 276].map(offered)).toEqual([false, false, true]);
});

it('follows a last chapter named after the credits, but no other', () => {
  watch('named', 3600, { next, chapters: [{ start: 0, title: 'Pilot' }, { start: 3400, title: 'Générique de fin' }] });
  expect([3399, 3400].map(offered)).toEqual([false, true]);
  watch('other', 3600, { next, chapters: [{ start: 0, title: 'Opening credits' }, { start: 3400, title: 'Escape' }] });
  expect([3400, 3540].map(offered)).toEqual([false, true]);
});

it('offers nothing after the last episode', () => {
  watch('last', 3600, {});
  expect(offered(3590)).toBe(false);
});

it('stays closed for this episode only, which the next one still follows', () => {
  watch('one', 3600);
  expect(offered(3550)).toBe(true);
  player.dismissNext();
  expect(offered(3560)).toBe(false);
  receive({ payload: { event: 'end-file', reason: 'eof', error: null } });
  expect(next.play).toHaveBeenCalledOnce();
  watch('two', 3600);
  expect(offered(3550)).toBe(true);
});
