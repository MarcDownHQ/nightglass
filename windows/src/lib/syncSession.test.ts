import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, MovieItem } from './models';

const { invoke, listen } = vi.hoisted(() => ({
  invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null),
  listen: vi.fn(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen, emitTo: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true, setFullscreen: vi.fn(), listen: vi.fn() }) }));

import { Withdrawn } from './errors';
import { options } from './options.svelte';
import { playPrompt } from './playPrompt.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { streamRef, type StreamRef, type SyncStatus } from './sync';
import { sync } from './sync.svelte';
import { multiview } from './tilesState.svelte';
import { widevine } from './widevine.svelte';

const say = listen.mock.calls.find(([name]) => name === 'sync')![1];
const mpv = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const status = (more: Partial<SyncStatus>) =>
  say({ payload: { session: sync['attempt'], role: 'host', state: 'hosting', code: '12-red-fox', followers: 0, uploads: [], host: null, restreamed: [], reason: null, ...more } });
const settled = () => new Promise((done) => setTimeout(done));
const loads = () => invoke.mock.calls.filter(([c]) => c === 'mpv_play').map(([, args]) => (args as { url: string }).url);
const channel = (id: string) => store.allChannels.find((c) => c.channel.id === id)!;

let streams: ((shared: boolean) => unknown)[];
/** What the relay answers when asked where the host's channel plays. */
let address: () => unknown;
/** The next stream asked for, answered by hand. */
const held = () => {
  let done!: (url: string) => void;
  let fail!: (e: unknown) => void;
  const answer = new Promise((yes, no) => {
    done = (url) => yes({ url, headers: {} });
    fail = no;
  });
  streams.push(() => answer);
  return { done, fail };
};

const page = new EventTarget();
vi.stubGlobal('addEventListener', page.addEventListener.bind(page));
vi.stubGlobal('removeEventListener', page.removeEventListener.bind(page));

beforeEach(() => {
  player.osd = null;
  streams = [];
  address = () => 'http://127.0.0.1/relay';
  invoke.mockImplementation(async (command, args) => {
    if (command === 'sync_restream_url') return address();
    if (command !== 'stream_url') return null;
    const { channel, share } = args as { channel: { id: string }; share: boolean };
    return streams.shift()?.(share) ?? { url: `test:${channel.id}${share ? ':shared' : ''}`, headers: {} };
  });
  options.restream = false;
  store.providers = [{ id: 'p', name: 'P', fields: [], resolvesStreams: true, presets: [] }];
  store.sources = [{ id: 's', name: 'Test', provider: 'p', config: {} }];
  store.catalogs = { s: { channels: ['one', 'two'].map((id, n) => ({ id, name: id, number: n, stream: '' })) } as unknown as Catalog };
});
afterEach(async () => {
  sync.stop();
  if (multiview.open) await multiview.close('sync');
  player.stop();
  player.recording = null;
  invoke.mockReset();
});

describe('The channel of a new host', () => {
  /** `one` plays, and hosting has asked for it again to be shared. */
  const hosting = async () => {
    await store.tune(channel('one'));
    expect(player.current?.shared).toBe(false);
    let answer!: () => void;
    streams = [() => new Promise((done) => (answer = () => done({ url: 'test:one:shared', headers: {} })))];
    status({});
    await vi.waitFor(() => expect(answer).toBeDefined());
    return answer;
  };

  it('opens again to be passed on', async () => {
    const answer = await hosting();
    answer();
    await settled();
    expect(loads()).toEqual(['test:one', 'test:one:shared']);
  });

  it('waits for a choice under way, whether it plays or is refused', async () => {
    for (const refused of [true, false]) {
      await store.tune(channel('one'));
      let answer!: () => void;
      streams = [() => new Promise((done, fail) => (answer = () => (refused ? fail('refused') : done({ url: 'test:two', headers: {} }))))];
      const opening = store.tune(channel('two'));
      await vi.waitFor(() => expect(answer).toBeDefined());
      status({});
      await settled();
      expect(loads()).toEqual(['test:one']);
      answer();
      await opening;
      await settled();
      expect(loads()).toEqual(refused ? ['test:one', 'test:one:shared'] : ['test:one', 'test:two', 'test:two:shared']);
      sync.stop();
      player.stop();
      invoke.mockClear();
    }
  });

  it('is left alone after a stop, another choice, a return to it, a reconnection or a recording', async () => {
    const changes: (() => unknown)[] = [
      () => sync.stop(),
      () => void playPrompt.starting('film', 's', 'A film'),
      async () => {
        await store.tune(channel('two'));
        await store.tune(channel('one'));
      },
      () => player.replace({ ...player.current!, url: 'test:one:reconnected' }),
      () => (player.recording = '/tmp/one.ts'),
    ];
    for (const change of changes) {
      const answer = await hosting();
      await change();
      const before = loads().length;
      answer();
      await settled();
      expect(loads()).toHaveLength(before);
      player.recording = null;
      sync.stop();
      player.stop();
    }
  });
});

describe('A guest who picks something while the host changes channel', () => {
  const hosted = (id: string) =>
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel(id)) }], main: 'main', grid: null } });
  const left = () => invoke.mock.calls.some(([c, args]) => c === 'sync_desync' && (args as { desynced: boolean }).desynced);
  const film = { id: 'sfilm', source: { id: 's', name: 'Test', provider: 'p', config: {} }, movie: { id: 'film', name: 'A film' } } as unknown as MovieItem;

  beforeEach(async () => {
    store.catalogs = { s: { channels: ['one', 'two', 'three'].map((id, n) => ({ id, name: id, number: n, stream: '' })), movies: [film.movie] } as unknown as Catalog };
    hosted('one');
    await vi.waitFor(() => expect(loads()).toEqual(['test:one:shared']));
    await settled();
  });

  it.each([true, false])('keeps the pick, and is back with the host if it is refused: %s', async (refused) => {
    const three = held();
    const opening = store.tune(channel('three'));
    await settled();
    hosted('two');
    await settled();
    expect(loads()).toHaveLength(1);
    if (refused) three.fail('refused');
    else three.done('test:three');
    await opening;
    await settled();
    expect(loads().at(-1)).toBe(refused ? 'test:two:shared' : 'test:three');
    expect(left()).toBe(!refused);
  });

  it.each([true, false])('keeps a pick made while the host’s channel was still opening, refused: %s', async (refused) => {
    const two = held();
    hosted('two');
    await settled();
    const three = held();
    const opening = store.tune(channel('three'));
    await settled();
    if (refused) three.fail('refused');
    else three.done('test:three');
    await opening;
    two.done('test:two:late');
    await settled();
    expect(loads().at(-1)).toBe(refused ? 'test:two:shared' : 'test:three');
    expect(loads()).not.toContain('test:two:late');
    expect(left()).toBe(!refused);
    hosted('one');
    await settled();
    expect(loads().at(-1)).toBe(refused ? 'test:one:shared' : 'test:three');
  });

  it('keeps a slow film the host changed channel under', async () => {
    let answer!: (p: unknown) => void;
    const answers = invoke.getMockImplementation()!;
    invoke.mockImplementation((command, args) => (command === 'movie_url' ? new Promise((done) => (answer = done)) : answers(command, args)));
    const opening = store.playMovie(film);
    await settled();
    hosted('two');
    await settled();
    answer({ url: 'test:film', headers: {} });
    await opening;
    await settled();
    expect(loads()).toEqual(['test:one:shared', 'test:film']);
    expect(invoke.mock.calls.filter(([c]) => c === 'stream_url')).toHaveLength(1);
    expect(left()).toBe(true);
  });

  it('still follows after a film of its own, played while the host showed nothing', async () => {
    invoke.mockImplementation(async (command) => (command.endsWith('_url') ? { url: `test:${command}`, headers: {} } : null));
    sync.stop();
    player.stop();
    await settled();
    await store.playMovie(film);
    await settled();
    status({ role: 'follower', state: 'waiting' });
    player.stop();
    await settled();
    expect(left()).toBe(false);
    hosted('two');
    await settled();
    expect(player.current?.title).toBe('two');
  });

  it('leaves with the channel already playing when that is the pick', async () => {
    const two = held();
    hosted('two');
    await settled();
    await store.tune(channel('one'));
    two.done('test:two:late');
    await settled();
    expect(loads()).toEqual(['test:one:shared']);
    expect(player.current?.item?.channel.id).toBe('one');
    expect(left()).toBe(true);
  });

  it('waits for the answer about protected content, and goes back to the host without it', async () => {
    const two = held();
    hosted('two');
    await settled();
    const barred = channel('three');
    await store.tune({ ...barred, channel: { ...barred.channel, protected: true } });
    two.done('test:two:late');
    await settled();
    expect(widevine.step).toBe('blocked');
    expect(loads()).toHaveLength(1);
    widevine.close();
    await settled();
    expect(loads().at(-1)).toBe('test:two:shared');
    expect(left()).toBe(false);
  });

  it('gives up what was still opening when it joined', async () => {
    sync.stop();
    player.stop();
    await settled();
    invoke.mockClear();
    const three = held();
    void store.tune(channel('three'));
    await settled();
    hosted('two');
    await settled();
    three.done('test:three');
    await settled();
    expect(loads()).toEqual(['test:two:shared']);
    expect(left()).toBe(false);
  });

  it('is back with the host after a resync asked for over a question about protected content', async () => {
    const barred = channel('three');
    await store.tune({ ...barred, channel: { ...barred.channel, protected: true } });
    await settled();
    sync.resync();
    hosted('two');
    await settled();
    expect(loads()).toHaveLength(1);
    widevine.close();
    await settled();
    expect(loads().at(-1)).toBe('test:two:shared');
  });

  it('stays when the host’s own channel is refused', async () => {
    held().fail('refused');
    hosted('two');
    await settled();
    expect(left()).toBe(false);
    hosted('three');
    await settled();
    expect(loads().at(-1)).toBe('test:three:shared');
  });

  const asked = () => invoke.mock.calls.filter(([c]) => c === 'stream_url').length;
  const signIn = { prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } };

  it.each(['slow', 'waiting for a sign-in'])('goes to the host’s next channel at once when the one before is %s', async (how) => {
    const two = held();
    hosted('two');
    if (how !== 'slow') two.fail(signIn);
    await settled();
    expect(!!playPrompt.prompt).toBe(how !== 'slow');
    hosted('three');
    expect(playPrompt.prompt).toBeNull();
    await settled();
    expect(loads()).toEqual(['test:one:shared', 'test:three:shared']);
    two.done('test:two:late');
    await settled();
    expect(loads()).toHaveLength(2);
    expect(left()).toBe(false);
  });

  it('keeps the sign-in of the host’s channel while the host stays on it, and not after', async () => {
    held().fail(signIn);
    hosted('two');
    await settled();
    const before = asked();
    status({ role: 'follower', state: 'following', restreamed: ['main'], host: { views: [{ id: 'main', stream: streamRef(channel('two')) }], main: 'main', grid: null } });
    await settled();
    expect(playPrompt.prompt?.code).toBe('1234');
    expect(asked()).toBe(before);
    status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
    expect(playPrompt.key).toBeNull();
    await playPrompt.retry();
    expect(asked()).toBe(before);
    expect(player.current?.item?.channel.id).toBe('one');
  });

  it.each([['pauses', () => player.onUser?.()], ['leaves', () => sync.stop()]])('gives up the sign-in of the host’s channel when the guest %s', async (_how, act) => {
    held().fail(signIn);
    hosted('two');
    await settled();
    expect(playPrompt.prompt).not.toBeNull();
    act();
    expect(playPrompt.key).toBeNull();
  });

  it('follows on while what plays signs in again by itself', async () => {
    sync.stop();
    player.stop();
    await store.tune(channel('one'));
    await settled();
    hosted('one');
    await settled();
    mpv({ payload: { event: 'playback-restart' } });
    held().fail(signIn);
    held().fail(signIn);
    mpv({ payload: { event: 'end-file', reason: 'error', error: null } });
    page.dispatchEvent(new Event('online'));
    await settled();
    expect(playPrompt.prompt).not.toBeNull();
    hosted('two');
    await settled();
    expect(loads().at(-1)).toBe('test:two:shared');
    expect(left()).toBe(false);
  });

  describe('what plays signs in again by itself for the host', () => {
    const elsewhere = () => status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: { ...streamRef(channel('one')), channel: 'elsewhere', name: 'Elsewhere' } }], main: 'main', grid: null } });
    const leaving: [string, () => void][] = [
      ['ends the session', () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })],
      ['shows nothing', () => status({ role: 'follower', state: 'waiting', host: { views: [], main: null, grid: null } })],
      ['shows a channel missing here', elsewhere],
    ];

    beforeEach(async () => {
      sync.stop();
      player.stop();
      await store.tune(channel('one'));
      await settled();
      hosted('one');
      await settled();
      mpv({ payload: { event: 'playback-restart' } });
    });
    const drops = async () => {
      mpv({ payload: { event: 'end-file', reason: 'error', error: null } });
      page.dispatchEvent(new Event('online'));
      await settled();
    };

    it.each(leaving)('and gives it up when the host %s', async (_how, leave) => {
      held().fail(signIn);
      held().fail(signIn);
      await drops();
      expect(playPrompt.prompt).not.toBeNull();
      const late = held();
      const answered = playPrompt.retry();
      const before = loads().length;
      leave();
      await settled();
      expect(playPrompt.key).toBeNull();
      late.done('test:one:late');
      await answered;
      await settled();
      expect(loads()).toHaveLength(before);
      expect(player.current).toBeNull();
    });

    it.each(leaving)('and asks nothing when the answer comes after the host %s', async (_how, leave) => {
      const late = held();
      await drops();
      leave();
      late.fail(signIn);
      await settled();
      expect(playPrompt.key).toBeNull();
      expect(!player.current || player.stopped).toBe(true);
      expect(player.loading).toBe(false);
    });

    it('and plays on once signed in while the host is still there', async () => {
      held().fail(signIn);
      held().fail(signIn);
      await drops();
      await playPrompt.retry();
      expect(loads().at(-1)).toBe('test:one:shared');
      expect(player.error).toBeNull();
      expect(left()).toBe(false);
    });
  });

  describe('a channel of the host that lost its signal', () => {
    beforeEach(async () => {
      sync.stop();
      player.stop();
      await settled();
      hosted('one');
      await settled();
      mpv({ payload: { event: 'playback-restart' } });
      invoke.mockClear();
    });
    const { navigator } = globalThis;
    afterEach(() => vi.stubGlobal('navigator', navigator));
    const drops = () => {
      vi.stubGlobal('navigator', { onLine: false });
      mpv({ payload: { event: 'end-file', reason: 'error', error: null } });
    };
    const online = async () => {
      page.dispatchEvent(new Event('online'));
      await settled();
    };

    it.each(['an address', 'a sign-in', 'an error'])('gives way to the next one, refused here, whatever comes late: %s', async (what) => {
      const late = held();
      drops();
      await online();
      held().fail('refused');
      hosted('two');
      await settled();
      expect(player.current?.item?.channel.id).toBe('two');
      expect(player.stopped).toBe(true);
      expect(player.reconnecting).toBe(0);
      if (what === 'an address') late.done('test:one:late');
      else late.fail(what === 'a sign-in' ? signIn : 'gone');
      await settled();
      expect(loads()).toEqual([]);
      expect(playPrompt.key).toBeNull();
      expect(player.error).toBe('refused');
      expect(sync.failing).toBe(true);
      sync.retry();
      await settled();
      expect(loads()).toEqual(['test:two:shared']);
      expect(left()).toBe(false);
    });

    it('gives way when the next one was refused before the signal was lost', async () => {
      held().fail('refused');
      hosted('two');
      await settled();
      expect(player.current?.item?.channel.id).toBe('one');
      drops();
      await settled();
      expect(player.current?.item?.channel.id).toBe('two');
      expect(player.error).toBe('refused');
      await online();
      expect(loads()).toEqual([]);
    });

    it('gives way while its stream is opening, which is stopped', async () => {
      drops();
      await online();
      expect(loads()).toEqual(['test:one:shared']);
      invoke.mockClear();
      held().fail('refused');
      hosted('two');
      await settled();
      expect(invoke).toHaveBeenCalledWith('mpv_command', { args: ['stop'] });
      expect(player.error).toBe('refused');
    });

    it('does not get in the way of the next one still opening', async () => {
      const late = held();
      drops();
      await online();
      const two = held();
      hosted('two');
      await settled();
      late.done('test:one:late');
      await settled();
      two.done('test:two');
      await settled();
      expect(loads().at(-1)).toBe('test:two');
      expect(player.current?.item?.channel.id).toBe('two');
    });

    it.each([
      ['the host ends', () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })],
      ['the guest leaves', () => sync.stop()],
    ])('asks for no sign-in once %s before the first attempt', async (_how, leave) => {
      drops();
      leave();
      held().fail(signIn);
      await online();
      expect(playPrompt.key).toBeNull();
      expect(loads()).toEqual([]);
      expect(player.stopped).toBe(true);
      expect(player.error).toBe('The provider asks you to sign in again.');
    });

    it('plays on by itself after the session when its source asks for nothing', async () => {
      drops();
      status({ role: 'follower', state: 'ended', reason: 'connectionLost' });
      await online();
      expect(loads()).toEqual(['test:one']);
    });

    it.each(['at once', 'while its own is asked for again'])('leaves the reason why the host’s was refused when the guest’s own opens again to be shared, the host’s known %s', async (when) => {
      sync.stop();
      player.stop();
      await settled();
      await store.tune(channel('three'));
      await store.tune(channel('one'));
      await settled();
      invoke.mockClear();
      const answers = invoke.getMockImplementation()!;
      const own: (() => void)[] = [];
      invoke.mockImplementation((command, args) => {
        const id = (args as { channel?: { id: string } } | undefined)?.channel?.id;
        if (command === 'stream_url' && id === 'two') return Promise.reject('refused');
        if (command === 'stream_url' && id === 'one') return new Promise((done) => own.push(() => done({ url: 'test:one:shared', headers: {} })));
        return answers(command, args);
      });
      if (when !== 'at once') {
        status({ role: 'follower', state: 'waiting' });
        await settled();
      }
      hosted('two');
      await settled();
      own.forEach((answer) => answer());
      await settled();
      own.forEach((answer) => answer());
      await settled();
      expect(loads()).toEqual(['test:one:shared']);
      expect(sync.refusal).toMatch(/^two · /);
      expect(player.refused).toBe(channel('two').id);
      expect(store.standing(store.allChannels)).toBe(store.allChannels.findIndex((c) => c.channel.id === 'two'));
      invoke.mockImplementation(answers);
      sync.retry();
      await settled();
      expect(loads().at(-1)).toBe('test:two:shared');
      expect(sync.refusal).toBeNull();
    });

    it('leaves the reason why the host’s was refused when the guest’s own goes on with its next feed', async () => {
      sync.stop();
      player.stop();
      await settled();
      const feeds = [channel('one'), channel('three')];
      await store.tune({ ...feeds[0], variants: feeds });
      streams = [() => Promise.reject('refused'), () => Promise.reject('refused')];
      hosted('two');
      await settled();
      const why = sync.refusal;
      expect(why).toMatch(/^two · /);
      mpv({ payload: { event: 'end-file', reason: 'error', error: 'gone' } });
      await settled();
      expect(player.current?.item?.channel.id).toBe('three');
      expect(sync.refusal).toBe(why);
      expect(left()).toBe(false);
    });

    it('leaves the guest its own channel, tuned again, and the reason why the host’s was refused', async () => {
      sync.stop();
      player.stop();
      await settled();
      await store.tune(channel('three'));
      mpv({ payload: { event: 'playback-restart' } });
      // Neither its shared stream nor the host's channel is to be had.
      streams = [() => Promise.reject('refused'), () => Promise.reject('refused')];
      hosted('two');
      await settled();
      invoke.mockClear();
      const why = sync.refusal;
      expect(why).toMatch(/^two · /);
      drops();
      await online();
      mpv({ payload: { event: 'playback-restart' } });
      expect(loads()).toEqual(['test:three:shared']);
      expect(player.current?.item?.channel.id).toBe('three');
      expect(sync.refusal).toBe(why);
    });

    describe('of the guest’s own, whose provider asks to sign in again', () => {
      const at = (id: string) => store.allChannels.findIndex((c) => c.channel.id === id);
      let why: string | null;
      beforeEach(async () => {
        sync.stop();
        player.stop();
        await settled();
        await store.tune(channel('three'));
        mpv({ payload: { event: 'playback-restart' } });
        streams = [() => Promise.reject('refused'), () => Promise.reject('refused')];
        hosted('two');
        await settled();
        why = sync.refusal;
        expect(why).toMatch(/^two · /);
        drops();
        invoke.mockClear();
      });

      it.each(['at once', 'once that is done'])('keeps the reason why the host’s was refused, and the place in the list: opened %s', async (when) => {
        held().fail(signIn);
        if (when !== 'at once') held().fail(signIn);
        await online();
        if (when !== 'at once') {
          expect(playPrompt.key).toBe(channel('three').id);
          expect(sync.refusal).toBe(why);
          expect(store.standing(store.allChannels)).toBe(at('two'));
          await playPrompt.retry();
          await settled();
        }
        expect(loads()).toEqual(['test:three:shared']);
        expect(playPrompt.key).toBeNull();
        expect(player.error).toBeNull();
        expect(sync.refusal).toBe(why);
        expect(store.standing(store.allChannels)).toBe(at('two'));
        expect(left()).toBe(false);
        sync.retry();
        await settled();
        expect(loads().at(-1)).toBe('test:two:shared');
        expect(sync.refusal).toBeNull();
      });

      it.each([
        ['refused', () => held().fail('gone')],
        ['open', () => {}],
      ])('forgets it with the session once its own is %s', async (_how, answer) => {
        held().fail(signIn);
        answer();
        await online();
        expect(player.refused).toBe(channel('two').id);
        sync.stop();
        await settled();
        expect(player.refused).toBeNull();
        expect(store.standing(store.allChannels)).toBe(at('three'));
      });

      it.each(['is refused', 'stops before its first picture'])('is the guest’s choice when retried in the player once it %s', async (how) => {
        held().fail(signIn);
        if (how === 'is refused') held().fail('gone');
        await online();
        if (how !== 'is refused') {
          mpv({ payload: { event: 'end-file', reason: 'error', error: 'gone' } });
          await settled();
        }
        expect(player.error).not.toBeNull();
        invoke.mockClear();
        const own = held();
        player.retry();
        hosted('one');
        await settled();
        expect(sync.failing).toBe(false);
        own.done('test:three:own');
        await settled();
        expect(loads()).toEqual(['test:three:own']);
        expect(player.current?.item?.channel.id).toBe('three');
        expect(left()).toBe(true);
      });

      it('gives way to the next channel of the host', async () => {
        held().fail(signIn);
        held().fail(signIn);
        await online();
        hosted('one');
        await settled();
        expect(playPrompt.key).toBeNull();
        expect(loads()).toEqual(['test:one:shared']);
        expect(sync.failing).toBe(false);
      });

      it('is the guest’s choice when picked by hand meanwhile', async () => {
        held().fail(signIn);
        held().fail(signIn);
        await online();
        await store.tune(channel('three'));
        await settled();
        expect(loads()).toHaveLength(1);
        expect(player.refused).toBeNull();
        expect(left()).toBe(true);
      });
    });

    it('is the guest’s choice when it is the next feed, given up before and picked by hand', async () => {
      sync.stop();
      player.stop();
      await settled();
      const feeds = [channel('one'), channel('three')];
      await store.tune({ ...feeds[0], variants: feeds });
      status({ role: 'follower', state: 'waiting' });
      await settled();
      held().fail(signIn);
      mpv({ payload: { event: 'end-file', reason: 'error', error: 'gone' } });
      await settled();
      expect(playPrompt.key).toBe(channel('three').id);
      hosted('two');
      await settled();
      expect(player.current?.item?.channel.id).toBe('two');
      await store.tune(channel('three'));
      await settled();
      expect(left()).toBe(true);
    });

    it('is tuned again while the host stays on it', async () => {
      drops();
      await online();
      expect(loads()).toEqual(['test:one:shared']);
      mpv({ payload: { event: 'playback-restart' } });
      expect(player.reconnecting).toBe(0);
      expect(player.error).toBeNull();
      expect(left()).toBe(false);
    });
  });

  it('is not failing before the next host shows something', async () => {
    sync.stop();
    player.stop();
    await settled();
    status({ role: 'follower', state: 'waiting' });
    expect(sync.failing).toBe(false);
  });

  it('leaves Retry to the picture when it is the host’s channel that failed there', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    expect([sync.failing, sync.playersToo]).toEqual([true, true]);
    hosted('three');
    held().fail('HTTP error 403');
    await settled();
    Object.assign(player, { error: null, ended: false });
    expect(sync.playersToo).toBe(false);
  });

  it('says it catches up while the channel loads', () => {
    player.loading = true;
    expect(sync.standing).toBe('Catching up with the host…');
    player.loading = false;
    expect(sync.standing).toBe('In sync with the host');
  });

  it('opens the host’s grid without the channel before it', async () => {
    const two = held();
    hosted('two');
    await settled();
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'tile0', stream: streamRef(channel('two')) }], main: 'tile0', grid: { count: 2, arrangement: 'equal' } } });
    two.done('test:two:late');
    await settled();
    expect(multiview.open).toBe(true);
    expect(loads()).toEqual(['test:one:shared']);
  });

  it('closes the question about protected content with the host’s channel it was about', async () => {
    held().fail({ protected: 'off' });
    hosted('two');
    await settled();
    expect(widevine.step).toBe('blocked');
    hosted('three');
    expect(widevine.step).toBeNull();
    await settled();
    expect(loads().at(-1)).toBe('test:three:shared');
  });

  it('can ask again for a channel of the host refused while the one before goes on', async () => {
    held().fail('refused');
    hosted('two');
    await settled();
    expect(player.current?.item?.channel.id).toBe('one');
    expect(sync.failing).toBe(true);
    expect(sync.refusal).toMatch(/^two · /);
    expect(player.osd).toBeNull();
    const before = asked();
    hosted('two');
    await settled();
    expect(asked()).toBe(before);
    sync.retry();
    await settled();
    expect(loads().at(-1)).toBe('test:two:shared');
    expect(sync.failing).toBe(false);
    expect(sync.refusal).toBeNull();
    expect(left()).toBe(false);
  });

  it('says in a message why a channel the guest picked was refused, not in the session', async () => {
    held().fail('refused');
    await store.tune(channel('two'));
    await settled();
    expect(player.osd).toMatch(/^two · /);
    expect(sync.refusal).toBeNull();
  });

  it('can ask again when the first channel of the host is refused, or its sign-in given up', async () => {
    for (const answer of ['refused', signIn]) {
      sync.stop();
      player.stop();
      await settled();
      held().fail(answer);
      hosted('two');
      await settled();
      if (answer === signIn) {
        expect(sync.failing).toBe(false);
        playPrompt.dismiss();
      }
      expect(sync.failing).toBe(true);
      sync.retry();
      await settled();
      expect(player.current?.item?.channel.id).toBe('two');
      expect(sync.failing).toBe(false);
    }
  });

  it('is not failing any more when the retry is pressed late', async () => {
    held().fail('refused');
    hosted('two');
    await settled();
    hosted('one');
    await settled();
    const before = loads().length;
    sync.retry();
    await settled();
    expect(player.error).toBeNull();
    expect(loads().length).toBe(before);
  });

  const nothing = () => status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: null }], main: 'main', grid: null } });

  it.each([
    ['the host shows nothing', nothing],
    ['the guest leaves', () => sync.stop()],
    ['the host ends', () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })],
  ])('has nothing to try again once %s after its first channel was refused', async (_when, over) => {
    sync.stop();
    player.stop();
    await settled();
    held().fail('refused');
    hosted('two');
    await settled();
    held().fail('refused');
    player.retry();
    await settled();
    expect(player.unopened?.id).toBe('stwo');
    over();
    await settled();
    expect(player.unopened).toBeNull();
    expect(player.error).toBeNull();
    expect(left()).toBe(false);
  });

  it('keeps the error of a channel the guest asked for, whatever the host does', async () => {
    sync.stop();
    player.stop();
    await settled();
    held().fail('refused');
    hosted('two');
    await settled();
    nothing();
    held().fail('refused');
    await store.tune(channel('one'));
    nothing();
    sync.stop();
    expect(player.unopened?.id).toBe('sone');
    expect(player.error).toBe('refused');
  });

  /** The guest is on `one`, which died, and the host moved on to `two`, refused here. */
  const deadThenRefused = async () => {
    hosted('one');
    await settled();
    Object.assign(player, { error: 'Stream ended.', ended: true });
    held().fail('refused');
    hosted('two');
    await settled();
    expect(player.current?.id).toBe('stwo');
  };

  it.each([
    ['the guest leaves', () => sync.stop()],
    ['the host has nothing on', nothing],
  ])('clears a refused channel that took the place of one that had given up as soon as %s', async (_when, over) => {
    await deadThenRefused();
    over();
    await settled();
    expect(player.current).toBeNull();
    expect(player.error).toBeNull();
    expect(left()).toBe(false);
  });

  it.each([
    ['refused', deadThenRefused],
    [
      'dead',
      async () => {
        hosted('two');
        await settled();
        Object.assign(player, { error: 'Stream ended.', ended: true });
      },
    ],
  ])('has no %s channel to try again once the host moved on and the sign-in for the next one is given up', async (_what, before) => {
    await before();
    held().fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
    hosted('one');
    await settled();
    expect(player.current?.id).toBe('stwo');
    playPrompt.cancel();
    await settled();
    expect(player.current).toBeNull();
    const count = loads().length;
    player.retry();
    await settled();
    expect(loads().length).toBe(count);
    expect(left()).toBe(false);
  });

  it('is back with the host when a pick made over a dead channel is refused', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    held().fail('refused');
    await store.tune(channel('three'));
    await settled();
    expect(left()).toBe(false);
    hosted('two');
    await settled();
    expect(player.current?.id).toBe('stwo');
    expect(left()).toBe(false);
  });

  it.each([
    ['gave up', async () => void Object.assign(player, { error: 'Stream ended.', ended: true }), 'sone'],
    [
      'was refused over another one',
      async () => {
        held().fail('refused');
        hosted('two');
        await settled();
      },
      'stwo',
    ],
    [
      'was the first one, and refused',
      async () => {
        sync.stop();
        player.stop();
        await settled();
        held().fail('refused');
        hosted('two');
        await settled();
      },
      'stwo',
    ],
  ])('says why a pick was refused while it goes back to a channel of the host that %s', async (_when, before, back) => {
    await before();
    held().fail('refused');
    await store.tune(channel('three'));
    await settled();
    expect(player.current?.id).toBe(back);
    expect(player.error).toBeNull();
    expect(player.osd).toMatch(/^three · /);
    expect(left()).toBe(false);
  });

  it('says why a pick was refused when the host is in Multi-view by then', async () => {
    const three = held();
    const opening = store.tune(channel('three'));
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'tile0', stream: streamRef(channel('two')) }], main: 'tile0', grid: { count: 2, arrangement: 'equal' } } });
    three.fail('refused');
    await opening;
    await settled();
    expect(multiview.open).toBe(true);
    expect(player.osd).toMatch(/^three · /);
  });

  it.each([
    ['the channel that gave up', 'one', async () => void Object.assign(player, { error: 'Stream ended.', ended: true }), 'two'],
    ['another one than the host’s, refused', 'three', () => deadThenRefused(), 'one'],
  ])('says nothing of a pick given up, for %s', async (_which, pick, before, next) => {
    await before();
    held().fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
    void store.tune(channel(pick));
    await settled();
    hosted(next);
    playPrompt.cancel();
    await settled();
    expect(player.current?.id).toBe(`s${next}`);
    expect(player.osd).toBeNull();
  });

  it.each([
    [
      'before the guest joined',
      async () => {
        sync.stop();
        player.stop();
        await settled();
        await store.tune(channel('one'));
        held().fail('refused');
        await store.tune(channel('three'));
        player.osd = null;
        hosted('two');
      },
    ],
    [
      'before a second try, given up',
      async () => {
        held().fail('refused');
        await store.tune(channel('three'));
        await settled();
        player.osd = null;
        held().fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
        void store.tune(channel('three'));
        await settled();
        hosted('two');
        playPrompt.cancel();
      },
    ],
  ])('says nothing again of a pick refused %s', async (_when, before) => {
    await before();
    await settled();
    expect(player.current?.id).toBe('stwo');
    expect(player.osd).toBeNull();
  });

  describe.each([
    [
      'played before joining',
      async () => {
        sync.stop();
        player.stop();
        await settled();
        await store.tune(channel('one'));
        hosted('one');
        await settled();
        Object.assign(player, { error: 'Stream ended.', ended: true });
      },
    ],
    [
      'picked again and refused',
      async () => {
        Object.assign(player, { error: 'Stream ended.', ended: true });
        held().fail('refused');
        await store.tune(channel('one'));
        await settled();
      },
    ],
    [
      'picked again with nothing playing, and refused',
      async () => {
        sync.stop();
        player.stop();
        await settled();
        held().fail('refused');
        hosted('one');
        await settled();
        held().fail('refused');
        held().fail('refused');
        await store.tune(channel('one'));
        await settled();
        expect(player.unopened?.id).toBe('sone');
      },
    ],
  ])('The host’s channel, %s', (_how, failed) => {
    const retries: [string, () => void][] = [['the session', () => sync.retry()], ['the player', () => player.retry()]];

    it.each(retries)('is left for the next one of the host while a Retry from %s is under way', async (_from, retry) => {
      await failed();
      const late = held();
      retry();
      await settled();
      hosted('two');
      expect(player.error).toBeNull();
      expect(player.loading).toBe(!!player.current);
      late.done('test:late');
      await settled();
      expect(loads().at(-1)).toBe('test:two:shared');
      expect(loads()).not.toContain('test:late');
      expect(left()).toBe(false);
    });

    it.each(retries)('does not start after the session, from a Retry of %s', async (_from, retry) => {
      await failed();
      const late = held();
      retry();
      await settled();
      status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
      late.done('test:late');
      await settled();
      expect(loads()).not.toContain('test:late');
      expect(player.current).toBeNull();
      expect(player.error).toBeNull();
    });

    it.each(retries)('has nothing to try again after a Retry of %s, once the host moved on and its next channel is given up', async (_from, retry) => {
      await failed();
      held().fail('refused');
      retry();
      await settled();
      expect(player.error).toBe('refused');
      expect(player.denied).toBeNull();
      held().fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
      hosted('two');
      await settled();
      playPrompt.cancel();
      await settled();
      expect(player.current).toBeNull();
      expect(player.error).toBeNull();
    });

    it.each(retries)('plays again from a Retry of %s, in sync', async (_from, retry) => {
      await failed();
      retry();
      await settled();
      expect(player.current?.id).toBe('sone');
      expect(player.current?.url).toBe('test:one:shared');
      expect(player.error).toBeNull();
      expect(left()).toBe(false);
    });
  });

  it('does not say it plays a channel that was refused in the place of a dead one', async () => {
    await deadThenRefused();
    const told = () => (invoke.mock.calls.filter(([c]) => c === 'sync_views').at(-1)![1] as { shows: { views: { stream: StreamRef | null }[] } }).shows.views[0].stream;
    expect(told()).toBeNull();
    player.retry();
    await settled();
    expect(told()?.name).toBe('two');
  });

  it('keeps the error of a pick the host once had on, while the host has nothing on', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    hosted('two');
    await settled();
    Object.assign(player, { error: 'Stream ended.', ended: true });
    held().fail('refused');
    const opening = store.tune(channel('one'));
    nothing();
    await opening;
    await settled();
    expect(player.current?.id).toBe('sone');
    expect(player.error).toBe('refused');
    expect(left()).toBe(false);
    hosted('two');
    await settled();
    expect(player.current?.id).toBe('stwo');
    expect(player.osd).toBeNull();
  });

  it('leaves the host when a pick made over a dead channel plays, or its player is stopped', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    await store.tune(channel('three'));
    await settled();
    expect(left()).toBe(true);
    sync.resync();
    await settled();
    invoke.mockClear();
    await deadThenRefused();
    player.stop();
    await settled();
    expect(left()).toBe(true);
  });

  it.each([true, false])('has nothing to try again when the host ends while a Retry is under way, answered: %s', async (answered) => {
    await deadThenRefused();
    const again = held();
    player.retry();
    await settled();
    status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
    await settled();
    expect(player.current).toBeNull();
    if (answered) again.done('test:two');
    else again.fail('refused');
    await settled();
    expect(player.current).toBeNull();
    expect(player.error).toBeNull();
  });

  it.each([
    ['ends the session', () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })],
    ['is left', () => sync.stop()],
  ])('has nothing to try again when the host %s during the sign-in for the next channel', async (_how, over) => {
    await deadThenRefused();
    held().fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
    hosted('one');
    await settled();
    over();
    await settled();
    expect(player.current).toBeNull();
    expect(playPrompt.prompt).toBeNull();
  });

  it('goes to what the host shows, not back to the dead channel, when Retry is pressed while the next one opens', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    const next = held();
    hosted('two');
    await settled();
    const count = loads().length;
    player.retry();
    await settled();
    expect(loads().length).toBe(count);
    expect(left()).toBe(false);
    next.done('test:two');
    await settled();
    expect(player.current?.id).toBe('stwo');
  });

  it('is rid of a dead channel though an answer the host no longer waits for is still due', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    const slow = held();
    hosted('two');
    await settled();
    nothing();
    await settled();
    expect(player.current).toBeNull();
    slow.done('test:two');
    await settled();
    expect(player.current).toBeNull();
    expect(left()).toBe(false);
  });

  it('retries the channel the host is on', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    const count = loads().length;
    player.retry();
    await settled();
    expect(loads().length).toBe(count + 1);
    expect(left()).toBe(false);
  });

  it('keeps the player of a dead channel while the next one of the host opens', async () => {
    hosted('one');
    await settled();
    Object.assign(player, { error: 'Stream ended.', ended: true });
    const next = held();
    const stop = vi.spyOn(player, 'stop');
    hosted('two');
    await settled();
    expect(player.current?.id).toBe('sone');
    next.done('test:two');
    await settled();
    expect(player.current?.id).toBe('stwo');
    expect(stop).not.toHaveBeenCalled();
    stop.mockRestore();
  });

  it('keeps the player of a dead channel while the address of the next one, through the host, is asked for', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    let answer!: (url: string) => void;
    address = () => new Promise<string>((done) => (answer = done));
    const stream = { ...streamRef(channel('two')), channel: 'nowhere', name: 'Nowhere' };
    status({ role: 'follower', state: 'following', restreamed: ['main'], host: { views: [{ id: 'main', stream }], main: 'main', grid: null } });
    await settled();
    expect(player.current?.id).toBe('sone');
    address = () => 'http://127.0.0.1/relay';
    answer('http://127.0.0.1/relay');
    await settled();
    expect(player.current?.title).toBe('Nowhere');
  });

  it('keeps the dead channel the guest brought, whatever the host shows', async () => {
    sync.stop();
    player.stop();
    await store.tune(channel('one'));
    nothing();
    await settled();
    Object.assign(player, { error: 'Stream ended.', ended: true });
    await settled();
    expect(player.current?.id).toBe('sone');
    const count = loads().length;
    player.retry();
    await settled();
    expect(loads().length).toBe(count + 1);
    Object.assign(player, { error: 'Stream ended.', ended: true });
    sync.stop();
    expect(player.current?.id).toBe('sone');
  });

  it('keeps the player of a dead channel while the last address asked for is due, whatever an older one answers', async () => {
    Object.assign(player, { error: 'Stream ended.', ended: true });
    const answers: ((url: string) => void)[] = [];
    address = () => new Promise<string>((done) => answers.push(done));
    for (const name of ['Nowhere', 'Elsewhere']) {
      const stream = { ...streamRef(channel('two')), channel: name, name };
      status({ role: 'follower', state: 'following', restreamed: ['main'], host: { views: [{ id: 'main', stream }], main: 'main', grid: null } });
      await settled();
    }
    answers[0]('http://127.0.0.1/old');
    await settled();
    expect(player.current?.id).toBe('sone');
    address = () => 'http://127.0.0.1/relay';
    answers[1]('http://127.0.0.1/relay');
    await settled();
    expect(player.current?.title).toBe('Elsewhere');
  });

  it('keeps a dead channel the host is still on, to try again', async () => {
    hosted('one');
    await settled();
    Object.assign(player, { error: 'Stream ended.', ended: true });
    await settled();
    expect(player.current?.id).toBe('sone');
  });

  it('is no longer failing once the host is back on what plays, or ends', async () => {
    held().fail('refused');
    hosted('two');
    await settled();
    hosted('one');
    await settled();
    expect(sync.failing).toBe(false);
    held().fail('refused');
    hosted('two');
    await settled();
    expect(sync.failing).toBe(true);
    status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
    expect(sync.failing).toBe(false);
  });

  it('keeps the channel already playing when that is the pick, while the host shows one it does not have', async () => {
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: { provider: 'x', channel: 'far', name: 'far', epg: null } }], main: 'main', grid: null } });
    await settled();
    expect(sync.missing).toEqual(['far']);
    await store.tune(channel('one'));
    await settled();
    expect(left()).toBe(true);
    hosted('two');
    await settled();
    expect(player.current?.item?.channel.id).toBe('one');
  });

  it('steps from what plays once a channel refused for the host is behind it', async () => {
    const after = [() => hosted('one'), () => player.onUser?.(), () => sync.stop(), () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })];
    for (const over of after) {
      sync.stop();
      player.stop();
      await settled();
      hosted('one');
      await settled();
      held().fail('refused');
      hosted('two');
      await settled();
      expect(store.standing(store.allChannels)).toBe(1);
      over();
      await settled();
      expect(player.refused).toBeNull();
      expect(store.standing(store.allChannels)).toBe(0);
    }
  });

  it('keeps its viewers when it asks to join another session', async () => {
    sync.stop();
    await settled();
    status({ followers: 1 });
    await sync.join('12-red-fox');
    expect(invoke.mock.calls.some(([c]) => c === 'sync_join')).toBe(false);
    expect(sync.hosting).toBe(true);
    sync.stop();
    invoke.mockImplementation(async (c) => {
      if (c === 'sync_join') throw 'WrongCode';
      return null;
    });
    await sync.join('12-red-fox');
    expect(sync.joinError).not.toBeNull();
    expect(store.together).toBe(false);
  });

  it('stays with the host when it asks for what the host shows', async () => {
    await store.tune(channel('one'));
    await settled();
    expect(left()).toBe(false);
  });
});

describe('A channel that only comes through the host', () => {
  const ref = (id: string): StreamRef => ({ provider: 'x', channel: id, name: id, epg: null });
  const passing = (id: string, restreamed = ['main']) =>
    status({ role: 'follower', state: 'following', restreamed, host: { views: [{ id: 'main', stream: ref(id) }], main: 'main', grid: null } });
  const plays = (url: string) => vi.waitFor(() => expect(loads().at(-1)).toBe(url));
  afterEach(() => vi.useRealTimers());

  it('leaves with the session, whoever ends it, and a local one stays', async () => {
    for (const end of [() => sync.stop(), () => status({ role: 'follower', state: 'ended', reason: 'hostLeft' })]) {
      passing('far');
      await plays('http://127.0.0.1/relay');
      expect(sync.passedOn).toEqual(['far']);
      end();
      expect(sync.passedOn).toEqual([]);
      expect(player.current).toBeNull();
      player.retry();
      await settled();
      expect(loads()).toHaveLength(1);

      passing('far');
      await store.tune(channel('two'));
      end();
      expect(player.current?.item?.channel.id).toBe('two');
      player.stop();
      await settled();
      sync.stop();
      await settled();
      invoke.mockClear();
    }
  });

  it('plays from its new address when the host passes it on again', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    address = () => 'http://127.0.0.1/again';
    passing('far', []);
    passing('far');
    await plays('http://127.0.0.1/again');
    expect(loads()).toHaveLength(2);
    passing('far');
    await settled();
    expect(loads()).toHaveLength(2);
    passing('far', ['main', 'tile3']);
    await settled();
    expect(loads()).toHaveLength(2);
    address = () => 'http://127.0.0.1/third';
    expect((await player.current!.fresh!()).url).toBe('http://127.0.0.1/third');
  });

  it('has no address any more once the host keeps it to itself', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    const { fresh } = player.current!;
    let answer!: (url: string) => void;
    address = () => new Promise((done) => (answer = done));
    const late = fresh!();
    await vi.waitFor(() => expect(answer).toBeDefined());
    passing('far', []);
    answer('http://127.0.0.1/late');
    await expect(late).rejects.toBeInstanceOf(Withdrawn);
    invoke.mockClear();
    await expect(fresh!()).rejects.toBeInstanceOf(Withdrawn);
    expect(invoke).not.toHaveBeenCalledWith('sync_restream_url', expect.anything());
  });

  it('does not open after a stop while its address was looked for', async () => {
    await store.tune(channel('one'));
    let answer!: (url: string) => void;
    address = () => new Promise((done) => (answer = done));
    held().fail('not shared');
    passing('far');
    await vi.waitFor(() => expect(answer).toBeDefined());
    player.stop();
    await settled();
    address = () => 'http://127.0.0.1/late';
    answer('http://127.0.0.1/late');
    await settled();
    expect(loads()).toEqual(['test:one']);
    expect(player.current).toBeNull();
  });

  it('goes when the host keeps it to itself, but not for the moment between two channels', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    vi.useFakeTimers();
    passing('other', []);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(player.current?.title).toBe('far');
    address = () => 'http://127.0.0.1/other';
    passing('other');
    await vi.advanceTimersByTimeAsync(10_000);
    expect(player.current?.title).toBe('other');
    passing('other', []);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(player.current).toBeNull();
    expect(invoke.mock.calls.some(([c]) => c === 'sync_desync')).toBe(false);
    address = () => 'http://127.0.0.1/back';
    passing('other');
    await vi.advanceTimersByTimeAsync(10);
    expect(loads().at(-1)).toBe('http://127.0.0.1/back');
  });

  it.each(['a sign-in', 'an address'])('goes without what the host shows next, still waiting for %s', async (what) => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    vi.useFakeTimers();
    passing('far', []);
    await vi.advanceTimersByTimeAsync(1000);
    const two = held();
    if (what === 'a sign-in') two.fail({ prompt: { message: 'Sign in', url: null, code: '1234', retryIn: null } });
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('two')) }], main: 'main', grid: null } });
    await vi.advanceTimersByTimeAsync(6000);
    expect(playPrompt.key).toBe(channel('two').id);
    expect(sync.failing).toBe(false);
    if (what === 'a sign-in') return expect(playPrompt.prompt?.code).toBe('1234');
    two.done('test:two');
    await vi.advanceTimersByTimeAsync(10);
    expect(player.current?.item?.channel.id).toBe('two');
  });

  it('goes when the host keeps it to itself though the guest is choosing something else', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    vi.useFakeTimers();
    const two = held();
    void store.tune(channel('two'));
    await vi.advanceTimersByTimeAsync(10);
    passing('far', []);
    await vi.advanceTimersByTimeAsync(3000);
    passing('far', []);
    expect(player.current?.title).toBe('far');
    await vi.advanceTimersByTimeAsync(3000);
    expect(player.current).toBeNull();
    expect(playPrompt.key).toBe(channel('two').id);
    two.done('test:two');
    await vi.advanceTimersByTimeAsync(10);
    expect(player.current?.item?.channel.id).toBe('two');
  });

  it('goes though the host went straight to a channel slow to open here', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    vi.useFakeTimers();
    const two = held();
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('two')) }], main: 'main', grid: null } });
    await vi.advanceTimersByTimeAsync(4000);
    expect(player.current?.title).toBe('far');
    await vi.advanceTimersByTimeAsync(2000);
    expect(player.current).toBeNull();
    expect(playPrompt.key).toBe(channel('two').id);
    expect(invoke.mock.calls.some(([c]) => c === 'sync_desync')).toBe(false);
    two.done('test:two');
    await vi.advanceTimersByTimeAsync(10);
    expect(player.current?.item?.channel.id).toBe('two');
  });

  it('goes again when it is lost in another session, or a second time in this one', async () => {
    for (const next of [() => sync.stop(), () => passing('other')]) {
      for (let i = 0; i < 2; i++) {
        passing('far');
        await plays('http://127.0.0.1/relay');
        vi.useFakeTimers();
        held();
        void store.tune(channel('two'));
        await vi.advanceTimersByTimeAsync(10);
        passing('far', []);
        await vi.advanceTimersByTimeAsync(3000);
        if (i) {
          passing('far');
          passing('far', []);
          await vi.advanceTimersByTimeAsync(3000);
          expect(player.current?.title).toBe('far');
        }
        await vi.advanceTimersByTimeAsync(3000);
        expect(player.current).toBeNull();
        playPrompt.cancel();
        vi.useRealTimers();
        next();
        await settled();
        streams = [];
        invoke.mockClear();
      }
      sync.stop();
      await settled();
    }
  });

  it('does not take the place of what the guest picked while its address was looked for', async () => {
    await store.tune(channel('one'));
    let answer!: (url: string) => void;
    address = () => new Promise((done) => (answer = done));
    held().fail('not shared');
    passing('far');
    await vi.waitFor(() => expect(answer).toBeDefined());
    const two = held();
    const opening = store.tune(channel('two'));
    await settled();
    address = () => 'http://127.0.0.1/late';
    answer('http://127.0.0.1/late');
    await settled();
    two.done('test:two');
    await opening;
    await settled();
    expect(loads()).toEqual(['test:one', 'test:two']);
  });

  it('does not take the place of what plays when the guest picks that again', async () => {
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('one')) }], main: 'main', grid: null } });
    await vi.waitFor(() => expect(loads()).toHaveLength(1));
    await settled();
    let answer!: (url: string) => void;
    address = () => new Promise((done) => (answer = done));
    passing('far');
    await vi.waitFor(() => expect(answer).toBeDefined());
    await store.tune(channel('one'));
    answer('http://127.0.0.1/late');
    await settled();
    expect(player.current?.item?.channel.id).toBe('one');
    expect(loads()).not.toContain('http://127.0.0.1/late');
    expect(invoke.mock.calls.some(([c]) => c === 'sync_desync')).toBe(true);
  });

  it('goes with the session without what the guest is turning protected content on for', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    held().fail({ protected: 'off' });
    await store.tune(channel('two'));
    let installed!: () => void;
    const answers = invoke.getMockImplementation()!;
    invoke.mockImplementation((c, args) => (c === 'widevine_install' ? new Promise((done) => (installed = () => done('4.10'))) : answers(c, args)));
    listen.mockResolvedValueOnce(() => {});
    const installing = widevine.install();
    await vi.waitFor(() => expect(installed).toBeDefined());
    status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
    expect(player.current).toBeNull();
    installed();
    await installing;
    await vi.waitFor(() => expect(player.current?.item?.channel.id).toBe('two'));
  });

  it('leaves its tile, and the others play on', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    const far = player.current!.item!;
    await multiview.show();
    await multiview.assign(0, far);
    await multiview.assign(1, channel('two'));
    sync.stop();
    expect(multiview.tiles.map((t) => t.item?.channel.id ?? null)).toEqual([null, 'two', null, null]);
  });

  it('is not watched alone once the session is over, before or while the grid closes', async () => {
    for (const early of [true, false]) {
      passing('far');
      await plays('http://127.0.0.1/relay');
      const far = player.current!.item!;
      await multiview.show();
      await multiview.assign(0, far);
      invoke.mockClear();
      if (early) sync.stop();
      const alone = multiview.watchAlone(0, far);
      sync.stop();
      await alone;
      expect(multiview.open).toBe(early);
      expect(loads()).toEqual([]);
      if (multiview.open) await multiview.close('sync');
      player.stop();
      await settled();
      invoke.mockClear();
    }
  });

  it('gives its place to what was asked for before the end', async () => {
    passing('far');
    await plays('http://127.0.0.1/relay');
    const two = held();
    const opening = store.tune(channel('two'));
    await settled();
    sync.stop();
    two.done('test:two');
    await opening;
    expect(player.current?.item?.channel.id).toBe('two');
  });
});

describe('A session given up', () => {
  const following = { session: 0, role: 'follower', state: 'following', code: null, followers: 0, uploads: [], restreamed: [], reason: null, host: { views: [{ id: 'main', stream: { name: 'one' } }], main: 'main', grid: null } };
  const native = () => {
    const answer: Record<string, (value: unknown) => void> = {};
    const usual = invoke.getMockImplementation()!;
    invoke.mockImplementation((c, args) => (c === 'sync_join' || c === 'sync_stop' ? new Promise((done) => (answer[c] = done)) : usual(c, args)));
    return answer;
  };

  it('is not joined by what was already on its way, and lets another one start', async () => {
    const answer = native();
    for (const early of [false, true]) {
      invoke.mockClear();
      void sync.join('1-a-b');
      await settled();
      if (early) status(following as never);
      sync.cancelJoin();
      status(following as never);
      answer.sync_join(following);
      void sync.join('2-c-d');
      await settled();
      expect(sync.status).toBeNull();
      expect(loads()).toEqual(early ? expect.anything() : []);
      expect(invoke.mock.calls.filter(([c]) => c === 'sync_join')).toHaveLength(1);
      answer.sync_stop(null);
      await vi.waitFor(() => expect(invoke.mock.calls.filter(([c]) => c === 'sync_join')).toHaveLength(2));
      answer.sync_join(following);
      await settled();
      expect(sync.status?.state).toBe('following');
      sync.stop();
      answer.sync_stop(null);
      await settled();
    }
    invoke.mockImplementation(async () => null);
  });

  it('stays given up when its last word comes after the native side has stopped', async () => {
    const shows = (id: string, session: number) => ({ ...following, session, host: { views: [{ id: 'main', stream: streamRef(channel(id)) }], main: 'main', grid: null } });
    const answer = native();
    void sync.join('1-a-b');
    await settled();
    const old = sync['attempt'];
    sync.cancelJoin();
    answer.sync_stop(null);
    await settled();
    say({ payload: shows('one', old) });
    await settled();
    expect(sync.status).toBeNull();
    expect(store.together).toBe(false);
    void sync.join('2-c-d');
    await settled();
    say({ payload: shows('one', old) });
    answer.sync_join(shows('two', sync['attempt']));
    await vi.waitFor(() => expect(loads()).toEqual(['test:two:shared']));
    sync.stop();
    answer.sync_stop(null);
    await settled();
    invoke.mockImplementation(async () => null);
  });

  it('is told to the native side by its number, and is not started once given up', async () => {
    await store.tune(channel('one'));
    invoke.mockClear();
    const usual = invoke.getMockImplementation()!;
    let refuse!: (e: unknown) => void;
    invoke.mockImplementation((c, args) => (c === 'sync_host' ? new Promise((_, no) => (refuse = no)) : usual(c, args)));
    const hosting = sync.host();
    await vi.waitFor(() => expect(refuse).toBeDefined());
    expect((invoke.mock.calls.find(([c]) => c === 'sync_host')![1] as { session: number }).session).toBe(sync['attempt']);
    sync.stop();
    refuse('Cancelled.');
    await expect(hosting).resolves.toBeUndefined();
    expect(sync.status).toBeNull();
  });

  it('does not take the next channel along when a film is over and its question about the one before is closed', async () => {
    store.catalogs = { s: { channels: ['one', 'two'].map((id, n) => ({ id, name: id, number: n, stream: '', protected: id === 'one' })) } as unknown as Catalog };
    const follow = (id: string) => status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel(id)) }], main: 'main', grid: null } });
    player.play({ id: 'film', live: false, url: 'test:film', title: 'Film', subtitle: '' });
    await settled();
    widevine.version = null;
    follow('one');
    await vi.waitFor(() => expect(widevine.step).toBe('blocked'));
    mpv({ payload: { event: 'playback-restart' } });
    mpv({ payload: { event: 'end-file', reason: 'eof', error: null } });
    expect(player.current?.id).toBe('film');
    const two = held();
    follow('two');
    await settled();
    expect(widevine.step).toBeNull();
    two.done('test:two');
    await vi.waitFor(() => expect(loads().at(-1)).toBe('test:two'));
  });

  it('does not open again what plays once the host has left', async () => {
    await store.tune(channel('one'));
    expect(player.current?.shared).toBe(false);
    const late = held();
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('one')) }], main: 'main', grid: null } });
    await vi.waitFor(() => expect(streams).toEqual([]));
    status({ role: 'follower', state: 'ended', reason: 'hostLeft' });
    late.done('test:late');
    await settled();
    expect(loads()).toEqual(['test:one']);
  });
});

describe('A grid', () => {
  const rect = { x: 0, y: 0, w: 400, h: 225, radius: 0 };
  const tile = listen.mock.calls.find(([name]) => name === 'tile')![1];
  const told = () => invoke.mock.calls.filter(([c]) => c.startsWith('tile_')).map(([c, args]) => {
    const { index, load, muted } = args as { index: number; load?: { url: string }; muted?: boolean };
    return [c, index, load?.url ?? muted].filter((v) => v !== undefined).join(' ');
  });
  const plays = () => told().filter((line) => line.startsWith('tile_play'));

  beforeEach(async () => {
    vi.stubGlobal('devicePixelRatio', 1);
    await multiview.show();
    for (const i of [0, 1, 2, 3]) {
      await multiview.clear(i);
      multiview.place(i, rect);
    }
    invoke.mockClear();
  });
  afterEach(() => vi.unstubAllGlobals());

  it('plays on until its shared stream is there, and stays if there is none', async () => {
    await multiview.assign(0, channel('one'));
    tile({ payload: { tile: 0, event: 'playback-restart' } });
    invoke.mockClear();
    const refused = held();
    status({});
    await settled();
    refused.fail({ prompt: { message: 'Sign in', url: null, code: null, retryIn: null } });
    await settled();
    expect(told()).toEqual([]);
    expect(multiview.playing(0)).toBe(true);
    expect(multiview.tiles[0].error).toBeNull();
    sync.stop();
    await settled();

    const late = held();
    status({});
    await settled();
    sync.stop();
    late.done('test:late');
    await settled();
    expect(told()).toEqual([]);

    status({});
    await settled();
    expect(plays()).toEqual(['tile_play 0 test:one:shared']);
    expect(multiview.tiles[0].shared).toBe(true);
  });

  it('shares a tile that was still opening when the session started', async () => {
    const one = held();
    void multiview.assign(0, channel('one'));
    await settled();
    status({});
    one.done('test:one');
    await vi.waitFor(() => expect(plays()).toEqual(['tile_play 0 test:one', 'tile_play 0 test:one:shared']));
  });

  it('is asked for again when another session starts before the first one had its answer', async () => {
    await multiview.assign(0, channel('one'));
    const first = held();
    status({});
    await settled();
    sync.stop();
    await settled();
    const second = held();
    status({});
    await settled();
    first.done('test:first');
    await settled();
    expect(plays()).toEqual(['tile_play 0 test:one']);
    second.done('test:second');
    await settled();
    expect(plays().at(-1)).toBe('tile_play 0 test:second');
  });

  it('keeps to the tiles on screen, whatever the layout was when a choice was made', async () => {
    await multiview.assign(0, channel('one'));
    await multiview.setLayout(2);
    multiview.swap(0, 2);
    expect(multiview.slots).toEqual([0, 1, 2, 3]);
    await multiview.assign(3, channel('two'));
    expect(multiview.shown.map((i) => multiview.tiles[i].item?.channel.id)).toContain('two');
    await multiview.setLayout(4);
  });

  it('is asked once for its shared stream, which a new channel in the tile makes useless', async () => {
    await multiview.assign(0, channel('one'));
    const late = held();
    invoke.mockClear();
    status({});
    await settled();
    options.restream = true;
    await settled();
    expect(invoke.mock.calls.filter(([c]) => c === 'stream_url')).toHaveLength(1);
    await multiview.assign(0, channel('two'));
    late.done('test:late');
    await settled();
    expect(plays()).toEqual(['tile_play 0 test:two:shared']);
  });

  const relayed = (restreamed = ['tile0']) =>
    status({
      role: 'follower', state: 'following', restreamed,
      host: { views: [{ id: 'tile0', stream: { provider: 'x', channel: 'far', name: 'far', epg: null } }], main: 'tile0', grid: { count: 2, arrangement: 'equal' } },
    });

  it('plays a host-only channel from its new address when it is passed on again', async () => {
    relayed();
    await vi.waitFor(() => expect(plays()).toEqual(['tile_play 0 http://127.0.0.1/relay']));
    relayed(['tile0', 'tile3']);
    await settled();
    expect(plays()).toHaveLength(1);
    address = () => 'http://127.0.0.1/again';
    relayed();
    await vi.waitFor(() => expect(plays().at(-1)).toBe('tile_play 0 http://127.0.0.1/again'));
  });

  it('opens again when the host is back on it before it finished closing', async () => {
    relayed();
    await vi.waitFor(() => expect(plays()).toHaveLength(1));
    const answers = invoke.getMockImplementation()!;
    let closed!: () => void;
    invoke.mockImplementation((c, args) => (c === 'tile_close' && (args as { index: number | null }).index === null ? new Promise((done) => (closed = () => done(null))) : answers(c, args)));
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('two')) }], main: 'main', grid: null } });
    await vi.waitFor(() => expect(closed).toBeDefined());
    relayed();
    await settled();
    invoke.mockImplementation(answers);
    closed();
    await vi.waitFor(() => expect(multiview.tiles[0].item?.channel.name).toBe('far'));
    expect(multiview.open).toBe(true);
    expect(loads()).toEqual([]);
    expect(invoke.mock.calls.filter(([c]) => c === 'tiles_mode').at(-1)![1]).toEqual({ on: true });
  });

  it('does not open once the host has gone back to one channel', async () => {
    await multiview.close('sync');
    await settled();
    const answers = invoke.getMockImplementation()!;
    let shown!: () => void;
    invoke.mockImplementation((c, args) => (c === 'tiles_mode' && (args as { on: boolean }).on ? new Promise((done) => (shown = () => done(null))) : answers(c, args)));
    relayed();
    await vi.waitFor(() => expect(shown).toBeDefined());
    status({ role: 'follower', state: 'following', host: { views: [{ id: 'main', stream: streamRef(channel('two')) }], main: 'main', grid: null } });
    await settled();
    shown();
    await vi.waitFor(() => expect(loads()).toEqual(['test:two:shared']));
    await settled();
    expect(multiview.tiles.map((t) => t.item)).toEqual([null, null, null, null]);
    expect(plays()).toEqual([]);
  });

  it('has its sound where the host has it now, whatever tile is slow to open', async () => {
    const show = (main: number) =>
      status({
        role: 'follower', state: 'following',
        host: { views: ['one', 'two'].map((id, i) => ({ id: `tile${i}`, stream: streamRef(channel(id)) })), main: `tile${main}`, grid: { count: 2, arrangement: 'equal' } },
      });
    const two = held();
    streams.unshift(() => ({ url: 'test:one', headers: {} }));
    show(1);
    await settled();
    expect(multiview.active).toBe(1);
    show(0);
    await settled();
    expect(multiview.active).toBe(0);
    two.done('test:two');
    await settled();
    expect(multiview.active).toBe(0);
    const played = invoke.mock.calls.filter(([c, args]) => c === 'tile_play' && (args as { index: number }).index === 1);
    expect(played.at(-1)![1]).toMatchObject({ muted: true });
  });

  it('tells a tile about the sound that moved while it was starting', async () => {
    const answers = invoke.getMockImplementation()!;
    let started!: () => void;
    invoke.mockImplementation((c, args) => (c === 'tile_play' ? new Promise((done) => (started = () => done(null))) : answers(c, args)));
    void multiview.assign(0, channel('one'));
    await vi.waitFor(() => expect(started).toBeDefined());
    await multiview.focus(1);
    invoke.mockClear();
    started();
    await settled();
    expect(told()).toContain('tile_mute 0 true');
  });
});
