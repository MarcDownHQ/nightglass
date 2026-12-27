import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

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

describe('a stream whose cache grows ten seconds at a time', () => {
  const START = 100;
  const BUFFER = 15;
  let clock = 0;
  let time = 0;
  let paused = false;
  let landsLate = 0;

  /** Seconds on the broadcaster's side: what a stream followed since the start would show. */
  const live = () => START + clock;
  const tell = () => {
    property('demuxer-cache-time', Math.ceil((live() + BUFFER) / 10) * 10);
    if (!paused) property('time-pos', time);
  };
  const wait = (seconds: number) => {
    for (let i = 0; i < seconds * 2; i++) {
      vi.advanceTimersByTime(500);
      clock += 0.5;
      if (!paused) time += 0.5;
      tell();
    }
  };
  const pause = (on: boolean) => {
    paused = on;
    property('pause', on);
  };
  const back = () => {
    invoke.mockClear();
    player.goLive();
    const [, { args }] = invoke.mock.calls.find(([name, call]: any) => name === 'mpv_command' && call.args[0] === 'seek') as any;
    if (paused) pause(false);
    // The old position is still told until the seek is over.
    wait(landsLate);
    time = Number(args[1]);
    tell();
  };

  beforeEach(() => {
    vi.useFakeTimers();
    clock = landsLate = 0;
    time = START;
    paused = false;
    player.play({ id: 'segments', live: true, url: 'test:segments', title: 'Live', subtitle: '' });
    property('time-pos', time);
    receive({ payload: { event: 'playback-restart' } });
    wait(3);
  });
  afterEach(() => vi.useRealTimers());

  it('is behind by the length of the pause, counted while it lasts and steady after', () => {
    expect(player.behind).toBe(0);
    pause(true);
    wait(5);
    expect(Math.round(player.behind)).toBe(5);
    wait(5);
    expect(Math.round(player.behind)).toBe(10);
    pause(false);
    const shown = new Set<number>();
    for (let i = 0; i < 40; i++) {
      wait(1);
      shown.add(player.behind);
      expect(player.liveEdge - player.time).toBe(player.behind);
    }
    expect([...shown].map(Math.round)).toEqual([10]);
  });

  it('goes back to where live is, however often', () => {
    for (const late of [0, 1, 2, 1]) {
      landsLate = late;
      pause(true);
      wait(13);
      back();
      expect(player.behind).toBe(0);
      expect(live() - time).toBeCloseTo(late, 0);
      wait(7);
      expect(player.behind).toBe(0);
    }
  });

  it('stays within the cache once it stopped growing', () => {
    pause(true);
    property('demuxer-cache-time', 130);
    clock += 300;
    vi.advanceTimersByTime(300_000);
    property('demuxer-cache-time', 131);
    expect(player.behind).toBeGreaterThan(3);
    expect(player.liveEdge).toBeLessThanOrEqual(131);
  });

  it('learns live again when the stream starts another timeline', () => {
    time = 5;
    clock = 5 - START;
    tell();
    wait(20);
    pause(true);
    wait(6);
    expect(Math.round(player.behind)).toBe(6);
  });
});
