import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke, listen } = vi.hoisted(() => ({
  invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null),
  listen: vi.fn(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true }) }));

import { player } from './player.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const buffering = (value: boolean) => receive({ payload: { event: 'property', name: 'paused-for-cache', value } });
const picture = () => {
  buffering(false);
  receive({ payload: { event: 'playback-restart' } });
};
const ended = (reason: 'eof' | 'error', error: string | null = null) => receive({ payload: { event: 'end-file', reason, error } });
const opened = () => invoke.mock.calls.filter(([command]) => command === 'mpv_play').length;
const channel = (fallback?: () => void) => ({ id: 'live', live: true, url: 'test:live', title: 'Live', subtitle: '', fallback });

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('navigator', { onLine: true });
  invoke.mockClear();
});
afterEach(() => {
  player.stop();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('A live stream that freezes', () => {
  it('runs out of attempts when each one shows a few pictures and stops, then tries the next feed', () => {
    const fallback = vi.fn();
    player.play(channel(fallback));
    for (let i = 0; i < 20 && !fallback.mock.calls.length; i++) {
      picture();
      vi.advanceTimersByTime(2_000);
      buffering(true);
      vi.advanceTimersByTime(20_000);
      vi.advanceTimersByTime(30_000);
    }
    expect(fallback).toHaveBeenCalledOnce();
    expect(opened()).toBe(9);
  });

  it('says so when there is no other feed', () => {
    player.play(channel());
    for (let i = 0; i < 9; i++) {
      picture();
      ended('eof');
      vi.advanceTimersByTime(30_000);
    }
    expect(player.error).toBe('Stream ended.');
    expect(player.loading).toBe(false);
    expect(player.reconnecting).toBe(0);
  });

  it('gives every attempt back to a stream that played steadily', () => {
    player.play(channel());
    for (let i = 0; i < 12; i++) {
      picture();
      vi.advanceTimersByTime(10_000);
      ended('error', 'reset');
      expect(player.reconnecting).toBe(1);
      vi.advanceTimersByTime(1_000);
    }
    expect(player.error).toBeNull();
  });

  it('watches an attempt whose player was already buffering and reports nothing new', () => {
    player.play(channel());
    picture();
    buffering(true);
    vi.advanceTimersByTime(21_000);
    expect(opened()).toBe(2);
    vi.advanceTimersByTime(22_000);
    expect(opened()).toBe(3);
    expect(player.reconnecting).toBe(2);
  });

  it('leaves an attempt alone once it plays', () => {
    player.play(channel());
    picture();
    buffering(true);
    vi.advanceTimersByTime(21_000);
    picture();
    vi.advanceTimersByTime(60_000);
    expect(opened()).toBe(2);
    expect(player.buffering).toBe(false);
  });

  it('tries the next feed at once when the first one never opened', () => {
    const fallback = vi.fn();
    player.play(channel(fallback));
    ended('error', 'refused');
    expect(fallback).toHaveBeenCalledOnce();
    expect(opened()).toBe(1);
  });
});
