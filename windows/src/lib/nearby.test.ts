import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { describe as offerFor, type Offer } from './handoff';
import type { LiveItem, MovieItem, SeriesItem, Episode, Programme } from './models';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('./device.svelte', () => ({ device: { form: 'desktop' } }));
vi.mock('./nav.svelte', () => ({ nav: {} }));
vi.mock('./widevine.svelte', () => ({ locked: () => false }));
vi.mock('./tilesState.svelte', () => ({ multiview: { open: false } }));
vi.mock('./player.svelte', () => ({
  player: {
    current: null,
    generation: 0,
    notify: vi.fn(),
    restoreMove: vi.fn(),
    moveSettings: () => ({}),
    livePosition: 0,
    releaseForMove: vi.fn(),
  },
}));
vi.mock('./store.svelte', () => ({
  store: {
    sources: [],
    channelsFrom: vi.fn(),
    moviesFrom: vi.fn(),
    seriesFrom: vi.fn(),
    loading: new Set(),
    progress: {},
    errors: {},
    prompts: {},
    tune: vi.fn(),
    playEpisode: vi.fn(),
    episodes: vi.fn(),
    playMovie: vi.fn(),
    playReplay: vi.fn(),
    programmes: vi.fn(),
    canReplay: vi.fn(),
  },
}));

const { nearby } = await import('./nearby.svelte');
const { player } = await import('./player.svelte');
const { store } = await import('./store.svelte');
const peer = { id: 'computer', name: 'desktop' as const, ready: true, known: true, session: 'session' };
const item = { source: { provider: 'm3u', name: 'TV', id: 'local', config: {} }, channel: { id: '3', name: 'France 3' } } as unknown as LiveItem;
const current = { id: '3', title: 'France 3', url: 'local', live: true, subtitle: '', media: { kind: 'live' as const, item } };
let offer: Offer;
let receive: (e: { payload: unknown }) => void;
const packets = () => invoke.mock.calls.filter(([cmd]) => cmd === 'nearby_peer').map(([, args]) => args.data);
function message(data: object) {
  receive({ payload: { ...peer, data } });
}
async function request() {
  message({ type: 'offer', offer });
  nearby.ask(nearby.offers[0]);
  await nearby.confirm(nearby.suggestion!);
  return packets().reverse().find((data) => data.type === 'take');
}

beforeEach(async () => {
  vi.useFakeTimers();
  vi.stubGlobal('document', { hidden: false, querySelector: () => null });
  vi.clearAllMocks();
  player.current = null;
  player.error = null;
  vi.mocked(store.channelsFrom).mockReturnValue([item]);
  store.sources = [item.source];
  store.prompts = {};
  invoke.mockImplementation(async (cmd: string) => (cmd === 'nearby_peers' ? [peer] : undefined));
  listen.mockImplementation(async (_, handler) => {
    receive = handler;
  });
  await nearby.init();
  nearby.open('devices');
  await nearby.enable(true);
  expect(nearby.panel).toBe('devices');
  nearby.close();
  offer = (await offerFor(current.media))!;
});
afterEach(async () => {
  await nearby.enable(false);
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('Nearby playback', () => {
  it('can accept live TV while replay catalogs load, still waiting for the sender to stop', async () => {
    store.loading.add('local');
    store.progress.local = { service: 'First', completed: 0, total: 2, movies: 0, series: 0 };
    try {
      expect(await request()).toMatchObject({ type: 'take' });
      expect(store.tune).not.toHaveBeenCalled();
    } finally {
      store.loading.delete('local');
      delete store.progress.local;
    }
  });

  it('looks for the provider across configured sources without changing the browsing filter', async () => {
    const other = { ...item.source, provider: 'other', id: 'other' };
    store.sources = [other, item.source];
    store.activeSource = other.id;
    try {
      expect(await request()).toMatchObject({ type: 'take' });
      expect(store.channelsFrom).toHaveBeenCalledWith([item.source]);
      expect(store.activeSource).toBe(other.id);
    } finally {
      store.activeSource = null;
    }
  });

  it('keeps the original playing when the local provider needs sign-in', async () => {
    store.prompts.local = { code: null, message: 'Sign in', url: null, retryIn: null };
    expect(await request()).toBeUndefined();
    expect(nearby.error).toContain('sign-in');
    expect(store.tune).not.toHaveBeenCalled();
  });
  it('requires a fresh stop confirmation even when the provider needs a delay', async () => {
    vi.mocked(store.tune).mockImplementationOnce(async () => {
      player.generation++;
      player.current = current;
    });
    const ticket = await request();
    expect(ticket.token).toBe(offer.token);
    message({ ...ticket, type: 'waiting', delay: 20 });
    await vi.advanceTimersByTimeAsync(20000);
    nearby.close();
    expect(nearby.panel).toBe('receive');
    expect(nearby.busy).toBe(true);
    expect(store.tune).not.toHaveBeenCalled();
    message({ ...ticket, type: 'stopped', position: 0 });
    await vi.waitFor(() => expect(store.tune).toHaveBeenCalledTimes(1));
    expect(store.tune).toHaveBeenCalledWith(item, { fullscreen: true, transferred: true });
    message({ ...ticket, type: 'stopped', position: 0 });
    expect(store.tune).toHaveBeenCalledTimes(1);
  });
  it('resolves artwork from the receiver without requesting playback', async () => {
    const { resolveOffer } = await import('./nearby.svelte');
    const movie = { source: item.source, movie: { id: 'm', name: 'Movie', poster: 'https://local.test/movie.jpg' } } as MovieItem;
    vi.mocked(store.moviesFrom).mockReturnValue([movie]);
    const preview = (await offerFor({ kind: 'movie', item: movie }))!;
    expect(JSON.stringify(preview)).not.toContain('local.test');
    const resolved = await resolveOffer(preview);
    expect(resolved?.media).toEqual({ kind: 'movie', item: movie });
    expect(store.playMovie).not.toHaveBeenCalled();
    expect(packets().some(data => data.type === 'take')).toBe(false);
  });

  it('resumes movies, episodes and replay at the final position, never the older preview position', async () => {
    const movie = { source: item.source, movie: { id: 'm', name: 'Movie' } } as MovieItem;
    const series = { source: item.source, series: { id: 's', name: 'Series' } } as SeriesItem;
    const episode = { id: 'e', title: 'Episode' } as Episode;
    const programme = { start: 123, end: 789, title: 'Replay' } as Programme;
    vi.mocked(store.moviesFrom).mockReturnValue([movie]);
    vi.mocked(store.seriesFrom).mockReturnValue([series]);
    vi.mocked(store.episodes).mockResolvedValue([episode]);
    vi.mocked(store.programmes).mockReturnValue([programme]);
    vi.mocked(store.canReplay).mockReturnValue(true);
    for (const media of [
      { kind: 'movie', item: movie },
      { kind: 'episode', item: series, episode },
      { kind: 'replay', item, programme },
    ] as const) {
      offer = (await offerFor(media))!;
      const play = media.kind === 'movie' ? store.playMovie : media.kind === 'episode' ? store.playEpisode : store.playReplay;
      vi.mocked(play).mockImplementationOnce(async () => {
        player.generation++;
        player.current = current;
      });
      const ticket = await request();
      expect(play).not.toHaveBeenCalled();
      message({ ...ticket, type: 'stopped', position: 153 });
      await vi.waitFor(() => expect(play).toHaveBeenCalledTimes(1));
      expect(vi.mocked(play).mock.calls[0].at(-1)).toBe(153);
      expect(player.restoreMove).toHaveBeenLastCalledWith(undefined, 153);
      player.current = null;
    }
  });

  it('consumes the permission even if the provider refuses the stream', async () => {
    const ticket = await request();
    message({ ...ticket, type: 'stopped', position: 0 });
    await vi.waitFor(() => expect(nearby.panel).toBeNull());
    await vi.advanceTimersByTimeAsync(30000);
    expect(store.tune).toHaveBeenCalledTimes(1);
    message({ ...ticket, type: 'stopped', position: 0 });
    expect(store.tune).toHaveBeenCalledTimes(1);
  });

  it('does not request a stop when the receiver goes into the background', async () => {
    const pending = request();
    vi.stubGlobal('document', { hidden: true, querySelector: () => null });
    expect(await pending).toBeUndefined();
    expect(nearby.busy).toBe(false);
  });

  it('does not claim to release a stream with an independent decoder', () => {
    player.current = { ...current, url: 'nightglass-cdm://example' };
    expect(nearby.transferable).toBeUndefined();
  });

  it('says that what plays is still starting rather than that it cannot move', () => {
    player.current = current;
    expect(nearby.starting).toBe(false);
    player.loading = true;
    expect(nearby.starting).toBe(true);
    expect(nearby.transferable).toBeFalsy();
    player.loading = false;
  });

  it('does not restore tracks or timing to a superseding selection', async () => {
    vi.mocked(store.tune).mockImplementationOnce(async () => {
      player.generation += 2;
      player.current = current;
    });
    const ticket = await request();
    message({ ...ticket, type: 'stopped', position: 15 });
    await vi.waitFor(() => expect(nearby.panel).toBeNull());
    expect(player.restoreMove).not.toHaveBeenCalled();
  });

  it('ignores a late confirmation after timeout', async () => {
    const ticket = await request();
    await vi.advanceTimersByTimeAsync(16000);
    message({ ...ticket, type: 'stopped', position: 0 });
    expect(nearby.busy).toBe(false);
    expect(nearby.error).toBeTruthy();
    expect(store.tune).not.toHaveBeenCalled();
  });
  it('defaults to a three-second delay unless explicitly changed for this source', () => {
    expect(nearby.delayFor('one')).toBe(3);
    nearby.setDelay('one', 0);
    expect(nearby.delayFor('one')).toBe(0);
    expect(nearby.delayFor('two')).toBe(3);
  });

  it('withholds confirmation when playback restarts during the delay', async () => {
    player.current = current;
    vi.mocked(player.releaseForMove).mockImplementationOnce(async () => {
      player.current = null;
    });
    nearby.setDelay('local', 5);
    await nearby.move(peer);
    await vi.advanceTimersByTimeAsync(0);
    const outgoing = packets().find((data) => data.offer?.requested);
    message({ type: 'take', token: outgoing.offer.token, request: crypto.randomUUID() });
    await vi.advanceTimersByTimeAsync(100);
    expect(packets().some((p) => p.type === 'waiting')).toBe(true);
    player.generation++;
    player.current = current;
    await vi.advanceTimersByTimeAsync(5100);
    expect(packets().some((p) => p.type === 'stopped')).toBe(false);
    expect(packets().some((p) => p.type === 'failed')).toBe(true);
  });
});
