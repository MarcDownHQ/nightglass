import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke, listen, isFullscreen } = vi.hoisted(() => ({
  invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null),
  listen: vi.fn(),
  isFullscreen: vi.fn(async () => true),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen }) }));

import { dial } from './nav.svelte';
import { friendly } from './errors';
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
  vi.stubGlobal('navigator', { onLine: true, language: 'en-US' });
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

  it('does not insist when a stream that dropped is refused', async () => {
    player.play(channel());
    picture();
    ended('error', 'reset');
    vi.advanceTimersByTime(1_000);
    ended('error', 'Response code: 403');
    expect(player.reconnecting).toBe(2);
    await vi.advanceTimersByTimeAsync(4_000);
    ended('error', 'Response code: 403');
    expect(player.error).toBe('Response code: 403');
    vi.advanceTimersByTime(120_000);
    expect(opened()).toBe(3);
  });

  describe('refused right after another stream of its source', () => {
    const from = (id: string, more = {}) => ({ ...channel(), id, source: 's', ...more });
    const zapped = (more = {}) => {
      player.play(from('one'));
      picture();
      player.play(from('two', more));
      ended('error', 'loading failed (HTTP 403)');
    };

    it('waits for the connection to be free, then opens', async () => {
      const free = vi.fn(async () => true);
      zapped({ free });
      expect(player.awaited).toContain('free the connection');
      expect(player.error).toBeNull();
      await vi.advanceTimersByTimeAsync(3_900);
      expect([free.mock.calls.length, opened()]).toEqual([0, 2]);
      await vi.advanceTimersByTimeAsync(200);
      expect([free.mock.calls.length, opened()]).toEqual([1, 3]);
      ended('error', 'loading failed (HTTP 403)');
      expect(player.error).toBe('loading failed (HTTP 403)');
      await vi.advanceTimersByTimeAsync(120_000);
      expect(opened()).toBe(3);
    });

    it('says that every connection is taken rather than ask again', async () => {
      zapped({ free: async () => false });
      await vi.advanceTimersByTimeAsync(4_100);
      expect(player.failed && friendly(player.failed)).toContain('Every connection of this account is in use');
      expect(opened()).toBe(2);
    });

    it('is forgotten when something else is chosen, and does not wait long after', async () => {
      const free = vi.fn(async () => true);
      zapped({ free });
      player.play(from('three'));
      expect(player.freeing).toBe(false);
      await vi.advanceTimersByTimeAsync(11_000);
      expect([free.mock.calls.length, opened()]).toEqual([0, 3]);
      ended('error', 'loading failed (HTTP 403)');
      expect(player.error).toBe('loading failed (HTTP 403)');
    });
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

  it('stops saying another feed is tried once that one failed too', () => {
    player.trying('Feed failed: trying Backup…');
    player.play(channel());
    expect(player.osd).toBe('Feed failed: trying Backup…');
    ended('error', 'refused');
    expect(player.error).toBe('refused');
    expect(player.osd).toBeNull();
  });

  it('keeps what another action said when a feed fails', () => {
    player.trying('Feed failed: trying Backup…');
    player.play(channel());
    player.notify('Muted');
    ended('error', 'refused');
    expect(player.osd).toBe('Muted');
  });
});

it('does not open full screen on nothing when playback stops meanwhile', async () => {
  let answer = (_: boolean) => {};
  isFullscreen.mockImplementationOnce(() => new Promise<boolean>((resolve) => (answer = resolve)));
  player.play(channel());
  const expanding = player.expand();
  player.stop();
  answer(false);
  await expanding;
  expect(player.expanded).toBe(false);
});

describe('A stream that gave up', () => {
  const sent = () => invoke.mock.calls.filter(([command]) => command === 'mpv_command' || command === 'record_path').length;
  const act = async () => {
    player.togglePause();
    player.seek(-10);
    player.seekTo(5);
    player.goLive();
    await player.toggleRecording();
  };

  it('takes no playback action until it is tried again', async () => {
    player.play({ ...channel(), transferred: true });
    ended('error', 'refused');
    expect(player.stopped).toBe(true);
    invoke.mockClear();
    await act();
    expect(sent()).toBe(0);
    player.retry();
    expect(player.stopped).toBe(false);
    player.togglePause();
    expect(sent()).toBe(1);
  });

  it('still stops a recording', async () => {
    player.play({ ...channel(), transferred: true });
    picture();
    player.recording = '/videos/live.ts';
    player.refuse('refused');
    ended('error', 'refused');
    await player.toggleRecording();
    expect(player.recording).toBeNull();
  });

  const asked = (again = vi.fn(async (): Promise<unknown> => null)) => ({ ...channel(), id: 'other', title: 'Other', url: '', again });

  it('leaves the channel that plays alone when another one is refused', () => {
    player.play(channel());
    picture();
    player.refuse('The server answered 500.', asked());
    expect(player.error).toBeNull();
    expect(player.stopped).toBe(false);
    expect(player.current?.id).toBe('live');
    expect(player.refused).toBe('other');
    expect(player.osd).toMatch(/^Other · /);
    invoke.mockClear();
    player.togglePause();
    expect(sent()).toBe(1);
    player.play({ ...channel(), id: 'third' });
    expect(player.refused).toBeNull();
  });

  it('gives its place to the next channel refused, whose retry never opens the old one', async () => {
    player.play({ ...channel(), transferred: true });
    ended('error', 'reset');
    const other = asked();
    player.refuse('The server answered 403.', other);
    expect(player.current?.id).toBe('other');
    expect(player.stopped).toBe(true);
    invoke.mockClear();
    player.retry();
    expect(player.error).toBeNull();
    expect(player.loading).toBe(true);
    await vi.waitFor(() => expect(player.error).toBe('The server answered 403.'));
    expect(other.again).toHaveBeenCalledOnce();
    expect(player.loading).toBe(false);
    expect(opened()).toBe(0);
  });

  it('counts as stopped when its last feed is refused', () => {
    player.play({ ...channel(() => player.refuse('The server answered 403.')) });
    ended('error', 'reset');
    expect(player.stopped).toBe(true);
    expect(player.loading).toBe(false);
  });
});

it('plays a refused channel once a retry finds its stream', async () => {
  player.play({ ...channel(), id: 'first', transferred: true });
  ended('error', 'reset');
  const found = { ...channel(), url: 'test:found' };
  player.refuse('The server answered 403.', { ...channel(), url: '', again: async () => player.play(found) });
  invoke.mockClear();
  player.retry();
  await Promise.resolve();
  expect(opened()).toBe(1);
  expect(player.current?.url).toBe('test:found');
  expect(player.error).toBeNull();
});

describe('A stream the player refuses late', () => {
  let refuse: (reason: string) => void;
  const settled = () => new Promise<void>((done) => queueMicrotask(() => queueMicrotask(done)));
  beforeEach(() => {
    invoke.mockImplementationOnce(async () => null);
    invoke.mockImplementationOnce(() => new Promise((_, reject) => (refuse = reject)));
    void invoke('first');
  });
  afterEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async () => null);
  });

  it('says nothing about the one opened since', async () => {
    player.play(channel());
    player.play({ ...channel(), id: 'other' });
    refuse('too late');
    await settled();
    expect(player.current?.id).toBe('other');
    expect(player.error).toBeNull();
    expect(player.stopped).toBe(false);
  });

  it('says nothing after Stop', async () => {
    player.play(channel());
    player.stop();
    refuse('too late');
    await settled();
    expect(player.error).toBeNull();
  });

  it('is told while it is still the one asked for', async () => {
    player.play(channel());
    refuse('refused');
    await settled();
    expect(player.error).toBe('refused');
    expect(player.stopped).toBe(true);
  });
});

describe('A channel refused while another plays', () => {
  const asked = { ...channel(), id: 'asked', title: 'Asked' };
  beforeEach(() => {
    player.play(channel());
    picture();
    player.refuse('The server answered 403.', asked);
  });

  it('is what zapping continues from, until the one playing is picked again', () => {
    expect(player.refused).toBe('asked');
    expect(player.osd).toContain('Asked');
    invoke.mockClear();
    player.play(channel());
    expect(player.refused).toBeNull();
    expect(player.osd).toBeNull();
    expect(opened()).toBe(0);
  });

  it('leaves no message over what plays next, and no other message is taken away', () => {
    player.play({ ...channel(), id: 'film', live: false });
    expect(player.osd).toBeNull();
    player.refuse('The server answered 403.', asked);
    player.notify('Muted');
    player.stop();
    expect(player.osd).toBe('Muted');
  });
});

it('names what was refused with nothing playing, and says it again when asked again', () => {
  const again = vi.fn(async () => {});
  player.refuse('The server answered 403.', { ...channel(), id: 'asked', title: 'Asked', again });
  expect(player.failure).toMatch(/^Asked · /);
  player.retry();
  expect(again).toHaveBeenCalledOnce();
  player.asking();
  expect(player.failure).toBeNull();
  player.retry();
  expect(again).toHaveBeenCalledOnce();
  player.play(channel());
  ended('error', 'reset');
  player.asking();
  expect(player.failure).toMatch(/^Live · /);
});

it('forgets the digits typed before Stop', () => {
  const tune = vi.fn();
  player.play(channel());
  dial.type('7', tune);
  player.stop();
  vi.advanceTimersByTime(2_000);
  expect(dial.digits).toBe('');
  expect(tune).not.toHaveBeenCalled();
});

it('never seeks before the start of a film', () => {
  player.play({ ...channel(), live: false });
  picture();
  player.seekTo(-18);
  expect(invoke).toHaveBeenLastCalledWith('mpv_command', { args: ['seek', '0', 'absolute'] });
});

describe('Jumps in a film', () => {
  const film = () => ({ ...channel(), id: 'film', live: false });
  const property = (name: string, value: unknown) => receive({ payload: { event: 'property', name, value } });
  const seeks = () => invoke.mock.calls.map(([, sent]) => (sent as { args?: string[] } | undefined)?.args).filter((args) => args?.[0] === 'seek');
  const playing = () => {
    player.play(film());
    picture();
    property('duration', 3000);
    property('time-pos', 100);
  };

  it('make one seek however many presses, and show at once where it leads', async () => {
    playing();
    for (let i = 0; i < 11; i++) {
      player.seek(10);
      vi.advanceTimersByTime(150);
      property('time-pos', 100 + i);
    }
    player.seek(-20);
    expect(player.time).toBe(190);
    expect(seeks()).toEqual([]);
    await vi.advanceTimersByTimeAsync(400);
    expect(seeks()).toEqual([['seek', '190', 'absolute+exact']]);
    property('time-pos', 191);
    expect(player.time).toBe(191);
  });

  it('stay within the film', async () => {
    playing();
    for (let i = 0; i < 12; i++) player.seek(-10);
    player.seek(10);
    await vi.advanceTimersByTimeAsync(400);
    for (let i = 0; i < 60; i++) player.seek(60);
    await vi.advanceTimersByTimeAsync(400);
    expect(seeks()).toEqual([['seek', '10', 'absolute+exact'], ['seek', '3000', 'absolute+exact']]);
  });

  it.each([
    ['another film', () => player.play({ ...film(), id: 'next' })],
    ['Stop', () => player.stop()],
    ['an error', () => ended('error', 'HTTP 458')],
  ])('are forgotten after %s', async (_, happens) => {
    playing();
    player.seek(10);
    happens();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(seeks()).toEqual([]);
  });

  it('give way to a place picked on the bar', async () => {
    playing();
    player.seek(10);
    player.seekTo(500);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(seeks()).toEqual([['seek', '500', 'absolute']]);
    property('time-pos', 501);
    expect(player.time).toBe(501);
  });

  it('leave a film that has no position yet to the player', () => {
    player.play({ ...film(), start: 900 });
    player.seek(10);
    expect(seeks()).toEqual([['seek', '10', 'relative+exact']]);
  });
});

describe('A film that breaks off', () => {
  const film = () => {
    const onprogress = vi.fn();
    player.play({ id: 'film', live: false, url: 'test:film', title: 'Film', subtitle: '', start: 60, onprogress });
    receive({ payload: { event: 'property', name: 'duration', value: 7200 } });
    picture();
    receive({ payload: { event: 'property', name: 'time-pos', value: 3600.5 } });
    return onprogress;
  };
  const options = () => (invoke.mock.calls.filter(([command]) => command === 'mpv_play').at(-1)![1] as { options: string }).options;

  it('keeps its place when the player forgets the position', () => {
    const onprogress = film();
    receive({ payload: { event: 'property', name: 'time-pos', value: null } });
    ended('error', 'reset');
    expect(player.time).toBe(3600.5);
    expect(onprogress).toHaveBeenLastCalledWith(3600.5, 7200, false);
  });

  it('goes on from there on Retry, and again when the first Retry fails too', () => {
    film();
    ended('error', 'reset');
    player.retry();
    expect(options()).toContain('start=3600');
    ended('error', 'reset');
    player.retry();
    expect(options()).toContain('start=3600');
  });
});

it('keeps the error of what was asked for last when what was refused before it lapses', () => {
  player.stop();
  player.refuse('refused', { ...channel(), id: 'host', url: '' }, () => false);
  player.refuse('refused', { ...channel(), id: 'mine', url: '' });
  player.lapse();
  expect(player.unopened?.id).toBe('mine');
  expect(player.error).toBe('refused');
});
