import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, Episode, LiveItem, MovieItem, SeriesItem } from './models';

const { invoke, listen } = vi.hoisted(() => ({
  invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null),
  listen: vi.fn(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen, emitTo: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true, setFullscreen: vi.fn(), listen: vi.fn() }) }));

import { library } from './library.svelte';
import { playPrompt } from './playPrompt.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { widevine } from './widevine.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const pip = listen.mock.calls.find(([name]) => name === 'pip-action')![1];
const property = (name: string, value: unknown) => receive({ payload: { event: 'property', name, value } });
const ended = (reason: 'eof' | 'error', error: string | null = null) => receive({ payload: { event: 'end-file', reason, error } });
const playing = () => receive({ payload: { event: 'playback-restart' } });
const settled = () => new Promise((done) => setTimeout(done));

const source = (id: string) => ({ id, name: id, provider: 'p', config: {} });
const channel = (id: string, name = 'City One') => ({ id: ':1', name, number: 1, stream: `test:${id}` });
const item = (id: string): LiveItem => store.allChannels.find((c) => c.source.id === id)!;
const merged = (): LiveItem => ({ ...item('a'), variants: [item('a'), item('b')] });
const show = { id: 'series', name: 'Harbour Lights', group: null };
const film = { id: 'film', name: 'The Lighthouse Keeper', group: null };
const series = () => ({ id: 'aseries', source: store.sources[0], series: show }) as unknown as SeriesItem;
const movie = () => ({ id: 'afilm', source: store.sources[0], movie: film }) as unknown as MovieItem;
const signIn = { prompt: { message: 'Sign in', url: null, code: null, retryIn: null } };

/** What each command answers, by source for a stream. */
let answers: Record<string, () => unknown>;
const urls = (command = 'mpv_play') => invoke.mock.calls.filter(([c]) => c === command).map(([, args]) => (args as { url: string }).url);

beforeEach(() => {
  answers = {};
  invoke.mockImplementation(async (command, args) => {
    const from = (args as { source?: { id: string } } | undefined)?.source?.id;
    if (command === 'stream_url') return answers[from!] ? answers[from!]() : { url: `test:${from}`, headers: {} };
    return answers[command]?.() ?? null;
  });
  store.providers = [{ id: 'p', name: 'P', fields: [], resolvesStreams: true, presets: [] }];
  store.sources = [source('a'), source('b')];
  store.activeSource = null;
  store.catalogs = { a: { channels: [channel('a')], series: [show], movies: [film] } as unknown as Catalog, b: { channels: [channel('b')] } as Catalog };
});
afterEach(() => {
  player.stop();
  player.osd = null;
  store.fallingBack = null;
  library.progress = {};
  invoke.mockReset();
});
const refuse = (reason: unknown) => () => { throw reason; };

describe('A season that lists an episode twice', () => {
  const episode = (id: string, number: number) => ({ id, title: id, season: 1, number, stream: `test:${id}` });
  const watch = async (ids: string[], id: string) => {
    answers.episodes = () => ids.map((id) => episode(id, Number(id.slice(1))));
    answers.episode_url = () => ({ url: 'test:episode', headers: {} });
    await store.playEpisode(series(), episode(id, 1) as never);
    playing();
  };

  it('goes on to the next one, and ends after the last', async () => {
    await watch(['e1', 'e1', 'e2'], 'e1');
    ended('eof');
    await vi.waitFor(() => expect(player.current?.title).toBe('e2'));
    await watch(['e1', 'e2', 'e2'], 'e2');
    ended('eof');
    expect(player.current).toBeNull();
  });
});

describe('A source removed', () => {
  it('takes its refused channel away from Retry', async () => {
    answers.a = refuse('refused');
    await store.tune(item('a'));
    expect(player.unopened?.id).toBe('a:1');
    store.remove(store.sources[0]);
    expect(player.error).toBeNull();
    player.retry();
    await settled();
    expect(urls()).toEqual([]);
  });

  it('leaves the refused channel of another source', async () => {
    answers.a = refuse('refused');
    await store.tune(item('a'));
    store.remove(store.sources[1]);
    expect(player.unopened?.id).toBe('a:1');
  });

  it('is no longer a feed, chosen or fallen back to', async () => {
    const both = merged();
    await store.tune(both);
    expect(store.feedsOf(both)).toHaveLength(2);
    store.remove(store.sources[1]);
    expect(store.feedsOf(player.current!.item!).map((v) => v.source.id)).toEqual(['a']);
    ended('error', 'reset');
    await settled();
    expect(urls()).toEqual(['test:a']);
    expect(player.error).toBe('reset');
    expect(player.loading).toBe(false);
  });

  it('changed since, is asked with its settings as they are', async () => {
    await store.tune(merged());
    store.sources = [store.sources[0], { ...source('b'), config: { password: 'new' } }];
    ended('error', 'reset');
    await settled();
    expect(invoke.mock.calls.filter(([c]) => c === 'stream_url').at(-1)![1]).toMatchObject({ source: { id: 'b', config: { password: 'new' } } });
  });
});

describe('A channel whose next feed asks to sign in', () => {
  beforeEach(async () => {
    answers.b = refuse(signIn);
    await store.tune(merged());
    ended('error', 'reset');
    await vi.waitFor(() => expect(playPrompt.prompt).not.toBeNull());
  });

  it('says why it stopped once that is cancelled, and plays again on Retry', async () => {
    playPrompt.dismiss();
    expect(player.error).toBe('reset');
    expect(player.loading).toBe(false);
    expect(store.fallingBack).toBeNull();
    player.retry();
    await vi.waitFor(() => expect(urls()).toHaveLength(2));
    expect(urls()).toEqual(['test:a', 'test:a']);
  });

  it('plays when it is chosen again', async () => {
    playPrompt.dismiss();
    await store.tune(merged());
    expect(urls()).toEqual(['test:a', 'test:a']);
    expect(player.error).toBeNull();
  });

  it('plays when it is chosen again before the sign-in is answered', async () => {
    await store.tune(merged());
    expect(playPrompt.prompt).toBeNull();
    expect(urls()).toEqual(['test:a', 'test:a']);
  });

  it('leaves the place to another choice', async () => {
    answers.b = () => ({ url: 'test:b', headers: {} });
    await store.tune(item('b'));
    expect(player.current?.id).toBe('b:1');
    expect(player.error).toBeNull();
  });
});

describe('An episode over', () => {
  const episode = (n: number) => ({ id: `${n}`, title: `Episode ${n}`, season: 1, episode: n }) as unknown as Episode;
  const list = [episode(1), episode(2)];
  let address: number;

  beforeEach(async () => {
    address = 0;
    answers.episode_url = () => ({ url: `test:${++address}`, headers: {} });
    answers.episodes = () => list;
    await store.playEpisode(series(), list[0]);
    playing();
    property('duration', 100);
    property('time-pos', 99);
  });

  it('gives its place to the next one the provider refuses, with a Retry', async () => {
    const first = player.current!.id;
    answers.episode_url = refuse('refused');
    ended('eof');
    expect(player.loading).toBe(true);
    await vi.waitFor(() => expect(player.error).toBe('refused'));
    expect(player.current).toMatchObject({ title: 'Episode 2' });
    expect(player.stopped).toBe(true);
    expect(player.duration).toBe(0);
    expect(library.progress[first].watched).toBe(true);
    player.retry();
    await vi.waitFor(() => expect(player.error).toBe('refused'));
    answers.episode_url = () => ({ url: 'test:next', headers: {} });
    player.retry();
    await vi.waitFor(() => expect(urls().at(-1)).toBe('test:next'));
    expect(player.current).toMatchObject({ title: 'Episode 2' });
    expect(player.error).toBeNull();
  });

  it('leaves when the next one asks to sign in and that is cancelled', async () => {
    answers.episode_url = refuse(signIn);
    ended('eof');
    await vi.waitFor(() => expect(playPrompt.prompt).not.toBeNull());
    playPrompt.dismiss();
    expect(player.current).toBeNull();
  });

  it('lets a newer choice win over the next one', async () => {
    let answer: (value: unknown) => void = undefined!;
    answers.episode_url = () => new Promise((done) => (answer = done));
    ended('eof');
    await vi.waitFor(() => expect(answer).toBeDefined());
    await store.tune(item('b'));
    answer({ url: 'test:late', headers: {} });
    await settled();
    expect(player.current?.id).toBe('b:1');
    expect(urls()).not.toContain('test:late');
  });

  it('keeps playing when an episode asked for meanwhile is refused', async () => {
    answers.episode_url = refuse('refused');
    answers.episodes = () => list;
    await store.playEpisode(series(), list[1]);
    expect(player.current).toMatchObject({ title: 'Episode 1' });
    expect(player.error).toBeNull();
    expect(player.osd).toContain('refused');
  });
});

describe('Play from the start', () => {
  const seeks = () => invoke.mock.calls.filter(([c, args]) => c === 'mpv_command' && (args as { args: string[] }).args[0] === 'seek').length;

  beforeEach(async () => {
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    await store.playMovie(movie());
    playing();
    property('duration', 7200);
    property('seekable', true);
    property('time-pos', 610);
  });

  it('goes back to the start of the film that plays, and only then', async () => {
    await store.playMovie(movie());
    expect(seeks()).toBe(0);
    await store.playMovie(movie(), true);
    expect(seeks()).toBe(1);
    expect(urls()).toEqual(['test:film']);
  });

  it('opens a film still loading again', async () => {
    player.play({ ...player.current!, id: 'other' });
    player.play({ ...player.current!, id: 'afilm' });
    await store.playMovie(movie(), true);
    expect(urls()).toHaveLength(4);
  });
});

describe('A refusal', () => {
  it('is counted each time, and its message leaves once something plays', async () => {
    const before = player.failures;
    answers.a = refuse('refused');
    await store.tune(item('a'));
    await store.tune(item('a'));
    expect(player.failures).toBe(before + 2);
    player.announce();
    expect(player.osd).toBe('City One · refused');
    await store.tune(item('b'));
    expect(player.osd).toBeNull();
  });

  it('leaves another message alone', async () => {
    answers.a = refuse('refused');
    await store.tune(item('a'));
    player.announce();
    player.notify('Reminder set');
    await store.tune(item('b'));
    expect(player.osd).toBe('Reminder set');
  });
});

describe('Fullscreen asked while a channel opens', () => {
  it('waits for it to play', async () => {
    let answer: (value: unknown) => void = undefined!;
    answers.a = () => new Promise((done) => (answer = done));
    const opening = store.tune(item('a'));
    store.expand(item('a'));
    expect(player.expanded).toBe(false);
    await vi.waitFor(() => expect(answer).toBeDefined());
    answer({ url: 'test:a', headers: {} });
    await opening;
    await vi.waitFor(() => expect(player.expanded).toBe(true));
  });

  it('is forgotten for another channel', async () => {
    answers.a = () => new Promise(() => {});
    void store.tune(item('a'));
    store.expand(item('a'));
    await store.tune(item('b'));
    await settled();
    expect(player.current?.id).toBe('b:1');
    expect(player.expanded).toBe(false);
  });
});

describe('Something kept from an earlier list', () => {
  afterEach(() => {
    library.pinHash = null;
    library.lockedGroups.clear();
    store.loading.clear();
    delete store.errors.a;
  });
  const lock = (group: string) => {
    library.pinHash = 'x';
    library.unlocked = false;
    library.lockedGroups.add(group.toLowerCase());
  };
  const listed = (over: object) => (store.catalogs = { ...store.catalogs, a: { channels: [{ ...channel('a'), ...over }], movies: [film], series: [show] } as unknown as Catalog });

  it('opens at the address its source gives now, on Retry too', async () => {
    store.providers = [{ id: 'p', name: 'P', fields: [], resolvesStreams: false, presets: [] }];
    const kept = item('a');
    listed({ stream: 'test:new' });
    await store.tune(kept);
    ended('error', 'reset');
    listed({ stream: 'test:newer' });
    player.retry();
    await vi.waitFor(() => expect(urls()).toEqual(['test:new', 'test:newer']));
  });

  it('is refused once its source no longer lists it, even when the list is empty', async () => {
    const kept = item('a');
    store.catalogs = { ...store.catalogs, a: { channels: [], movies: [], series: [] } as unknown as Catalog };
    expect(store.has(kept)).toBe(false);
    await store.tune(kept);
    expect(player.error).toContain('no longer');
    expect(urls()).toEqual([]);
  });

  it('is refused while its category is locked', async () => {
    listed({ group: 'Sports' });
    const kept = item('a');
    expect(store.has(kept)).toBe(true);
    lock('sports');
    expect(store.has(kept)).toBe(false);
    await store.tune(kept);
    expect(player.error).toContain('locked');
    expect(urls()).toEqual([]);
  });

  it('is refused after its source is removed: a series page asks for nothing', async () => {
    const kept = series();
    store.remove(store.sources[0]);
    invoke.mockClear();
    expect(store.has(kept)).toBe(false);
    expect(await store.episodes(kept).catch(String)).toContain('removed');
    await store.playEpisode(kept, { id: '1', title: 'Pilot' } as Episode);
    expect(invoke.mock.calls.filter(([c]) => c === 'episodes' || c === 'episode_url')).toEqual([]);
  });

  it('waits for the list of a source just edited', async () => {
    const kept = item('a');
    let answer: (value: unknown) => void = undefined!;
    answers.catalog = () => new Promise((done) => (answer = done));
    const { a: _, ...rest } = store.catalogs;
    store.catalogs = rest;
    const refreshing = store.refresh(store.sources[0]);
    const opening = store.tune(kept);
    await settled();
    expect(invoke.mock.calls.filter(([c]) => c === 'stream_url')).toEqual([]);
    answer({ channels: [{ ...channel('a'), stream: 'test:new' }], movies: [], series: [], epgUrl: null });
    await refreshing;
    await opening;
    expect(invoke.mock.calls.find(([c]) => c === 'stream_url')![1]).toMatchObject({ channel: { stream: 'test:new' } });
  });
});

describe('A film that ends while something else is opening', () => {
  let answer: ((value: unknown) => void) | undefined;
  let fail: ((reason: unknown) => void) | undefined;
  let opening: Promise<void>;

  beforeEach(async () => {
    answer = undefined;
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    answers.b = () => new Promise((done, no) => ([answer, fail] = [done, no]));
    await store.playMovie(movie());
    playing();
    property('duration', 100);
    opening = store.tune(item('b'));
    await vi.waitFor(() => expect(answer).toBeDefined());
    ended('eof');
  });

  it('gives it the place once it opens', async () => {
    expect(player.loading).toBe(true);
    answer!({ url: 'test:b', headers: {} });
    await opening;
    expect(player.current?.id).toBe('b:1');
    expect(urls()).toEqual(['test:film', 'test:b']);
  });

  it('gives it the place when it is refused, with a Retry', async () => {
    fail!('refused');
    await opening;
    expect(player.current?.id).toBe('b:1');
    expect(player.error).toBe('refused');
  });

  it('leaves when it asks to sign in and that is cancelled', async () => {
    fail!(signIn);
    await opening;
    playPrompt.dismiss();
    expect(player.current).toBeNull();
  });
});

describe('Play from the start, over an earlier choice', () => {
  it('drops the choice still opening and the refusal before it', async () => {
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    await store.playMovie(movie());
    playing();
    property('duration', 7200);
    property('seekable', true);
    property('time-pos', 610);
    answers.b = refuse('refused');
    await store.tune(item('b'));
    expect(player.osd).toContain('refused');
    let answer: (value: unknown) => void = undefined!;
    answers.a = () => new Promise((done) => (answer = done));
    const opening = store.tune(item('a'));
    await vi.waitFor(() => expect(answer).toBeDefined());
    await store.playMovie(movie(), true);
    expect(player.refused).toBeNull();
    expect(player.osd).toBeNull();
    answer({ url: 'test:a', headers: {} });
    await opening;
    expect(urls()).toEqual(['test:film']);
  });
});

describe('A series listed from the last episode to the first', () => {
  const list = [3, 2, 1].map((n) => ({ id: `${n}`, title: `Episode ${n}`, season: 1, number: n }) as Episode);

  it('plays forward', async () => {
    answers.episodes = () => list;
    answers.episode_url = () => ({ url: 'test:e', headers: {} });
    const episodes = await store.episodes(series());
    expect(episodes.map((e) => e.number)).toEqual([1, 2, 3]);
    await store.playEpisode(series(), episodes[0]);
    playing();
    property('duration', 100);
    ended('eof');
    await vi.waitFor(() => expect(player.current).toMatchObject({ title: 'Episode 2' }));
  });
});

describe('A stream that stopped in the mini player window', () => {
  it('opens again from there, and a stopped one gets no window', async () => {
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    await store.playMovie(movie());
    playing();
    await player.togglePip();
    expect(player.pip).toBe(true);
    ended('error', 'reset');
    player.pip = false;
    invoke.mockClear();
    await player.togglePip();
    expect(player.pip).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith('pip_open');
    pip({ payload: 'retry' });
    await vi.waitFor(() => expect(urls()).toEqual(['test:film']));
  });
});

/** An answer given by hand: `asked` once the command waits for it. */
const held = () => {
  let answer: (value: unknown) => void = undefined!;
  let fail: (reason: unknown) => void = undefined!;
  const give = () => new Promise((done, no) => ([answer, fail] = [done, no]));
  return { give, asked: () => vi.waitFor(() => expect(answer).toBeDefined()), answer: (value: unknown) => answer(value), fail: (reason: unknown) => fail(reason) };
};
const film_ = async () => {
  answers.movie_url = () => ({ url: 'test:film', headers: {} });
  await store.playMovie(movie());
  playing();
  property('duration', 7200);
  property('seekable', true);
  property('time-pos', 610);
};

describe('An address that comes after its source, its entry or its lock changed', () => {
  afterEach(() => {
    library.pinHash = null;
    library.lockedGroups.clear();
  });

  it('does not play a channel whose category was locked meanwhile', async () => {
    store.catalogs = { ...store.catalogs, a: { ...store.catalogs.a, channels: [{ ...channel('a'), group: 'Sports' }] } as unknown as Catalog };
    library.pinHash = 'x';
    library.unlocked = true;
    library.lockedGroups.add('sports');
    const late = held();
    answers.a = late.give;
    const opening = store.tune(item('a'));
    await late.asked();
    library.unlocked = false;
    late.answer({ url: 'test:a', headers: {} });
    await opening;
    expect(urls()).toEqual([]);
    expect(player.error).toContain('locked');
  });

  it('asks again when the entry changed, and refuses one that is gone', async () => {
    const [first, second] = [held(), held()];
    const waiting = [first.give, second.give];
    answers.a = () => waiting.shift()!();
    const opening = store.tune(item('a'));
    await first.asked();
    const other = (channels: unknown[]) => (store.catalogs = { ...store.catalogs, a: { ...store.catalogs.a, channels } as unknown as Catalog });
    other([{ ...channel('a'), stream: 'test:new' }]);
    first.answer({ url: 'test:old', headers: {} });
    await second.asked();
    expect(invoke.mock.calls.filter(([c]) => c === 'stream_url').at(-1)![1]).toMatchObject({ channel: { stream: 'test:new' } });
    other([]);
    second.answer({ url: 'test:new', headers: {} });
    await opening;
    expect(urls()).toEqual([]);
    expect(player.error).toContain('no longer');
  });

  it('asks a source without a list for it, and shows its sign-in instead of the old address', async () => {
    const kept = item('a');
    const { a: _, ...rest } = store.catalogs;
    store.catalogs = rest;
    answers.catalog = refuse(signIn);
    expect(store.has(kept)).toBe(false);
    await store.tune(kept);
    expect(urls()).toEqual([]);
    expect(playPrompt.prompt?.message).toBe('Sign in');
    answers.catalog = () => ({ channels: [channel('a')], movies: [], series: [], epgUrl: null });
    await playPrompt.retry();
    expect(urls()).toEqual(['test:a']);
    delete store.prompts.a;
  });
});

describe('An episode from the Continue row', () => {
  const listed = (stream: string) => () => [1, 2].map((n) => ({ id: `${n}`, title: `Episode ${n}`, season: 1, number: n, stream: `${stream}:${n}` }));
  const saved = { id: '1', title: 'Episode 1', season: 1, number: 1, stream: 'test:old:1' } as Episode;
  const asked = () => invoke.mock.calls.filter(([c]) => c === 'episode_url').map(([, args]) => (args as { episode: Episode }).episode.stream);

  it('plays from the list its source gives now, on Retry too, and its address is not kept', async () => {
    answers.episodes = listed('test:new');
    answers.episode_url = () => ({ url: 'test:e', headers: {} });
    await store.playEpisode(series(), saved);
    playing();
    property('duration', 2700);
    property('time-pos', 130);
    expect(asked()).toEqual(['test:new:1']);
    expect(JSON.stringify(library.progress)).not.toContain('test:new');
    answers.episodes = listed('test:newer');
    ended('error', 'reset');
    player.retry();
    await vi.waitFor(() => expect(asked()).toEqual(['test:new:1', 'test:newer:1']));
  });

  it('is looked up in a new list on Retry when its address was refused', async () => {
    answers.episodes = listed('test:old');
    await store.episodes(series());
    answers.episode_url = refuse('expired');
    await store.playEpisode(series(), saved);
    expect(player.osd).toContain('expired');
    answers.episodes = listed('test:new');
    answers.episode_url = () => ({ url: 'test:e', headers: {} });
    await store.playEpisode(series(), saved);
    expect(asked()).toEqual(['test:old:1', 'test:new:1']);
  });

  it('comes from the last list asked for, whichever arrives last', async () => {
    const [first, second] = [held(), held()];
    const waiting = [first.give, second.give];
    answers.episodes = () => waiting.shift()!();
    answers.episode_url = () => ({ url: 'test:e', headers: {} });
    const pages = [store.episodes(series()), store.episodes(series())];
    await second.asked();
    second.answer(listed('test:new')());
    await pages[1];
    first.answer(listed('test:old')());
    expect((await pages[0])[0]).toMatchObject({ stream: 'test:new:1' });
    await store.playEpisode(series(), saved);
    expect(asked()).toEqual(['test:new:1']);
  });

  it('does not play when a refresh, or its page, no longer lists it', async () => {
    const late = held();
    answers.episodes = listed('test:old');
    answers.episode_url = late.give;
    const opening = store.playEpisode(series(), saved);
    await late.asked();
    answers.episodes = () => [];
    store.catalogs = { ...store.catalogs, a: { ...store.catalogs.a, series: [{ ...show }] } as unknown as Catalog };
    late.answer({ url: 'test:e', headers: {} });
    await opening;
    expect(urls()).toEqual([]);
    expect(player.osd).toContain('no longer');

    const again = held();
    answers.episodes = listed('test:old');
    answers.episode_url = again.give;
    const reopening = store.playEpisode(series(), saved);
    await again.asked();
    answers.episodes = () => [];
    await store.episodes(series());
    again.answer({ url: 'test:e', headers: {} });
    await reopening;
    expect(urls()).toEqual([]);
  });

  it('leaves with its source once refused', async () => {
    answers.episodes = listed('test:new');
    answers.episode_url = () => ({ url: 'test:e', headers: {} });
    await store.playEpisode(series(), saved);
    playing();
    property('duration', 100);
    answers.episode_url = refuse('refused');
    ended('eof');
    await vi.waitFor(() => expect(player.error).toBe('refused'));
    store.remove(store.sources[1]);
    expect(player.current?.title).toBe('Episode 2');
    store.remove(store.sources[0]);
    expect(player.current).toBeNull();
    expect(player.error).toBeNull();
  });

  it('is refused when it is gone', async () => {
    answers.episodes = () => [];
    await store.playEpisode(series(), saved);
    expect(asked()).toEqual([]);
    expect(player.osd).toContain('no longer');
  });
});

describe('A signal lost', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('navigator', { onLine: true });
    vi.stubGlobal('removeEventListener', vi.fn());
  });
  afterEach(() => {
    player.stop();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('comes back at the address its source gives now', async () => {
    await store.tune(item('a'));
    playing();
    answers.a = () => ({ url: 'test:new', headers: {} });
    ended('eof');
    await vi.advanceTimersByTimeAsync(1000);
    expect(urls()).toEqual(['test:a', 'test:new']);
  });

  it('keeps trying while the source does not answer, and stops at once when the channel is gone', async () => {
    await store.tune(item('a'));
    playing();
    answers.a = refuse('offline');
    ended('eof');
    await vi.advanceTimersByTimeAsync(1000);
    expect(player.reconnecting).toBe(2);
    store.catalogs = { ...store.catalogs, a: { channels: [], movies: [], series: [] } as unknown as Catalog };
    await vi.advanceTimersByTimeAsync(2000);
    expect(player.reconnecting).toBe(0);
    expect(player.error).toContain('no longer');
    expect(urls()).toEqual(['test:a']);
  });

  it('asks to sign in again when its source wants it', async () => {
    await store.tune(item('a'));
    playing();
    answers.a = refuse(signIn);
    ended('eof');
    await vi.advanceTimersByTimeAsync(1000);
    expect(playPrompt.prompt?.message).toBe('Sign in');
    playPrompt.dismiss();
    expect(player.error).toBeTruthy();
    expect(player.loading).toBe(false);
  });
});

describe('Retry', () => {
  it('asks for the channel of a host that was left', async () => {
    let following = true;
    answers.a = refuse('refused');
    await store.tune(item('a'), { wanted: () => following });
    following = false;
    delete answers.a;
    player.retry();
    await vi.waitFor(() => expect(urls()).toEqual(['test:a']));
  });

  it('keeps a film reduced', async () => {
    await film_();
    expect(player.expanded).toBe(true);
    await player.minimize();
    ended('error', 'reset');
    player.retry();
    await vi.waitFor(() => expect(urls()).toHaveLength(2));
    await settled();
    expect(player.expanded).toBe(false);
  });

  it('leaves the error of the channel before to the one asked for since', async () => {
    answers.a = refuse('refused');
    await store.tune(item('a'));
    const [again, other] = [held(), held()];
    answers.a = again.give;
    answers.b = other.give;
    player.current = { id: 'a:1', title: 'City One', url: '', live: true, again: () => store.tune(item('a')) } as unknown as typeof player.current;
    player.error = 'refused';
    player.retry();
    await again.asked();
    const opening = store.tune(item('b'));
    await other.asked();
    again.answer({ url: 'test:a', headers: {} });
    await settled();
    expect(player.error).toBeNull();
    other.answer({ url: 'test:b', headers: {} });
    await opening;
    expect(urls()).toEqual(['test:b']);
  });
});

describe('A second Retry on the same channel', () => {
  it('is not undone by the end of the first', async () => {
    await store.tune(item('a'));
    ended('error', 'reset');
    expect(player.error).toBe('reset');
    const [first, second] = [held(), held()];
    const waiting = [first.give, second.give];
    answers.a = () => waiting.shift()!();
    player.retry();
    await first.asked();
    const opening = store.tune(item('a'));
    await second.asked();
    first.fail('late');
    await settled();
    expect(player.error).toBeNull();
    expect(player.loading).toBe(true);
    second.answer({ url: 'test:again', headers: {} });
    await opening;
    expect(urls()).toEqual(['test:a', 'test:again']);
  });
});

describe('A protected choice while protected content is off', () => {
  const kept = { ...film, protected: true };
  const locked_ = () => ({ ...movie(), movie: kept }) as unknown as MovieItem;
  afterEach(() => {
    widevine.close();
    widevine.version = null;
  });

  it('takes the place of the one still opening', async () => {
    const choices = [
      () => store.tune({ ...item('b'), channel: { ...item('b').channel, protected: true } } as LiveItem),
      () => store.playMovie(locked_()),
      () => store.playEpisode(series(), { id: '1', title: 'Episode 1', season: 1, number: 1, protected: true } as Episode),
      () => store.playReplay({ ...item('b'), channel: { ...item('b').channel, protected: true } } as LiveItem, { title: 'Matchday', start: 10, end: 20 } as never),
    ];
    for (const choose of choices) {
      const late = held();
      answers.a = late.give;
      const opening = store.tune(item('a'));
      await late.asked();
      await choose();
      expect(widevine.step).toBe('blocked');
      late.answer({ url: 'test:a', headers: {} });
      await opening;
      expect(urls()).toEqual([]);
      widevine.close();
    }
  });

  it.each(['turned on', 'given up'])('is waited for when what plays ends meanwhile: %s', async (choice) => {
    answers.widevine_install = () => '4';
    answers.movie_url = () => ({ url: 'test:first', headers: {} });
    listen.mockResolvedValue(() => {});
    await store.playMovie(movie());
    playing();
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    await store.playMovie(locked_());
    ended('eof');
    expect(player.current).not.toBeNull();
    if (choice === 'given up') {
      widevine.close();
      expect(player.current).toBeNull();
      return;
    }
    await widevine.install();
    await vi.waitFor(() => expect(urls()).toEqual(['test:first', 'test:film']));
  });

  it('plays once it is on, unless something else was chosen', async () => {
    answers.widevine_install = () => '4';
    answers.movie_url = () => ({ url: 'test:film', headers: {} });
    listen.mockResolvedValue(() => {});
    await store.playMovie(locked_());
    await widevine.install();
    await vi.waitFor(() => expect(urls()).toEqual(['test:film']));
    widevine.version = null;
    player.stop();
    await store.playMovie(locked_());
    await store.tune(item('b'));
    await widevine.install();
    await settled();
    expect(urls()).toEqual(['test:film', 'test:b']);
  });
});

describe('A choice made while something plays', () => {
  it('is undone by Start over', async () => {
    await film_();
    const late = held();
    answers.b = late.give;
    const opening = store.tune(item('b'));
    await late.asked();
    expect(player.startOver()).toBe(true);
    late.answer({ url: 'test:b', headers: {} });
    await opening;
    expect(urls()).toEqual(['test:film']);
  });

  it('takes the refusal of the one before it off the screen', async () => {
    await film_();
    answers.a = refuse('refused');
    await store.tune(item('a'));
    expect(player.osd).toContain('refused');
    const late = held();
    answers.b = late.give;
    void store.tune(item('b'));
    expect(player.osd).toBeNull();
    player.stop();
  });

  it('takes a refused film or replay off the screen too', async () => {
    answers.movie_url = refuse('refused');
    await store.playMovie(movie());
    expect(player.osd).toContain('refused');
    answers.b = held().give;
    void store.tune(item('b'));
    expect(player.osd).toBeNull();
    player.stop();
  });

  it('outlives the source of what plays', async () => {
    await store.tune(item('a'));
    playing();
    const late = held();
    answers.b = late.give;
    const opening = store.tune(item('b'));
    await late.asked();
    store.remove(store.sources[0]);
    expect(player.current).toBeNull();
    late.answer({ url: 'test:b', headers: {} });
    await opening;
    expect(urls()).toEqual(['test:a', 'test:b']);
  });

  it('is where the next step starts from', async () => {
    const rows = [item('a'), item('b')];
    await store.tune(rows[0]);
    playing();
    expect(store.standing(rows)).toBe(0);
    answers.b = held().give;
    void store.tune(rows[1]);
    expect(store.standing(rows)).toBe(1);
    expect(store.standing([rows[0]])).toBe(0);
    player.stop();
    expect(store.standing(rows)).toBe(-1);
  });

  it('keeps a refused replay on screen with Retry when the film ends first', async () => {
    await film_();
    const late = held();
    answers.catchup_url = late.give;
    const opening = store.playReplay(item('b'), { title: 'Matchday', start: 10, end: 20 } as never);
    await late.asked();
    ended('eof');
    late.fail('refused');
    await opening;
    expect(player.current).toMatchObject({ id: 'replay:b:1:10', title: 'Matchday' });
    answers.catchup_url = () => ({ url: 'test:replay', headers: {} });
    player.retry();
    await vi.waitFor(() => expect(urls()).toEqual(['test:film', 'test:replay']));
  });
});
