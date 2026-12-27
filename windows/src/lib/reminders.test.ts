import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from './models';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null) }));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(), emitTo: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true, setFullscreen: vi.fn(), listen: vi.fn() }) }));

import { listen } from '@tauri-apps/api/event';
import { library } from './library.svelte';
import { nav } from './nav.svelte';
import { playPrompt } from './playPrompt.svelte';
import { player } from './player.svelte';
import { reminders } from './reminders.svelte';
import { store } from './store.svelte';
import { widevine } from './widevine.svelte';

const send = vi.mocked(listen).mock.calls.find(([name]) => name === 'mpv')![1] as unknown as (e: unknown) => void;
const START = 1_900_000_000;
const about = (channel: string, end = START + 600) => ({ channel, channelName: 'City One', title: 'News', start: START, end });
const lists = (channel: object) => ({ channels: [{ id: 'one', name: 'City One', number: 1, stream: '', group: 'News', ...channel }] }) as unknown as Catalog;
const due = (r = about('aone')) => {
  library.reminders = [r];
  reminders.check();
  return reminders.offered[0];
};

beforeEach(() => {
  vi.useFakeTimers({ now: START * 1000 });
  player.osd = null;
  store.loadingSources = false;
  store.sources = ['a', 'b'].map((id) => ({ id, name: id, provider: 'p', config: {} }));
  store.catalogs = { a: lists({}), b: lists({}) };
  nav.section = 'home';
  player.play({ id: 'film', live: false, url: 'test:film', title: 'Film', subtitle: '' });
});
afterEach(() => {
  for (const r of reminders.offered) reminders.dismiss(r);
  nav.focusChannel = null;
  store.activeSource = null;
  store.loadingSources = false;
  store.sourcesError = null;
  library.pinHash = null;
  library.lockedGroups.clear();
  library.hiddenChannels.clear();
  widevine.close();
  player.stop();
  vi.useRealTimers();
});

describe('A reminder', () => {
  it('asks for its channel, from a source that is not shown too', () => {
    store.setActive('b');
    reminders.watch(due());
    expect(nav.focusChannel).toBe('aone');
    expect(nav.section).toBe('live');
    expect(store.find('aone')?.source.id).toBe('a');
    expect(reminders.offered).toEqual([]);
    expect(player.current?.id).toBe('film');
  });

  it.each([
    ['removed', () => void (store.sources = store.sources.slice(1)), 'City One is no longer in your channels', false],
    ['hidden', () => void library.hiddenChannels.add('aone'), 'City One is no longer in your channels', false],
    ['behind the PIN', () => void ((library.pinHash = 'x'), library.lockedGroups.add('news')), 'City One is behind the parental PIN', true],
    ['not loaded', () => void (store.catalogs = { b: lists({}) }), 'City One is not available right now', true],
    ['asked for before the sources are read', () => void ((store.sources = []), (store.loadingSources = true)), 'City One is not available right now', true],
    ['in sources that could not be read', () => void ((store.sources = []), (store.sourcesError = 'locked')), 'City One is not available right now', true],
  ] as [string, () => void, string, boolean][])('leaves what plays alone when the channel is %s, and says so', (_what, change, said, kept) => {
    const r = due();
    change();
    reminders.watch(r);
    expect(kept ? reminders.note(r) : player.osd).toBe(said);
    expect(kept ? player.osd : reminders.note(r)).toBeNull();
    expect(player.current?.id).toBe('film');
    expect(nav.focusChannel).toBeNull();
    expect(nav.section).toBe('home');
    expect(reminders.offered.length).toBe(kept ? 1 : 0);
  });

  it('asks about protected content before anything changes', () => {
    store.catalogs = { a: lists({ protected: true }) };
    reminders.watch(due());
    expect(widevine.waiting).toBe(true);
    expect(nav.focusChannel).toBeNull();
    expect(reminders.offered.length).toBe(1);
  });

  it.each(['has ended', 'is no longer listed', 'opens'])('lets a film that is over go once protected content is on: its program %s', async (what) => {
    vi.mocked(listen).mockResolvedValue(() => {});
    store.catalogs = { a: lists({ protected: true }) };
    reminders.watch(due());
    send({ payload: { event: 'playback-restart' } });
    send({ payload: { event: 'end-file', reason: 'eof', error: null } });
    expect(player.current?.id).toBe('film');
    if (what === 'has ended') vi.setSystemTime((START + 700) * 1000);
    if (what === 'is no longer listed') store.catalogs = { a: { channels: [] } as unknown as Catalog };
    invoke.mockImplementation(async (c) => (c === 'widevine_install' ? '4' : null));
    await widevine.install();
    await vi.advanceTimersByTimeAsync(0);
    expect(player.current?.id).toBe(what === 'opens' ? 'film' : undefined);
    expect(nav.focusChannel).toBe(what === 'opens' ? 'aone' : null);
    widevine.version = null;
  });

  it('says why it could not be followed for a moment, under its own title', () => {
    const r = due();
    const later = { ...about('btwo'), channelName: 'Meridian' };
    library.reminders = [later];
    reminders.check();
    store.catalogs = {};
    reminders.watch(r);
    vi.advanceTimersByTime(3000);
    reminders.watch(r);
    vi.advanceTimersByTime(4000);
    expect(reminders.note(r)).toBe('City One is not available right now');
    expect(reminders.note(reminders.offered[1])).toBeNull();
    vi.advanceTimersByTime(1000);
    expect(reminders.note(r)).toBeNull();
  });

  it('is the last choice: what was opening before a protected one does not play', () => {
    store.catalogs = { a: lists({ protected: true }) };
    const token = playPrompt.starting('slow', 'a', 'Slow');
    reminders.watch(due());
    expect(playPrompt.wanted(token)).toBe(false);
    expect(store.choosing).toBe('aone');
  });

  it('is asked again once protected content is on: a program over by then opens nothing', () => {
    store.catalogs = { a: lists({ protected: true }) };
    const again = vi.spyOn(store, 'barredFrom');
    reminders.watch(due());
    vi.setSystemTime((START + 601) * 1000);
    void again.mock.calls[0][2]();
    expect(nav.focusChannel).toBeNull();
    expect(nav.section).toBe('home');
    expect(player.osd).toBe('News has ended');
    again.mockRestore();
  });

  it('fires once: it is still set while it is offered, and asking again cancels it', () => {
    const r = due();
    expect(library.hasReminder(r.channel, r.start)).toBe(true);
    library.toggleReminder(about('aone'));
    expect(reminders.offered).toEqual([]);
    expect(library.reminders).toEqual([]);
    expect(reminders.check()).toEqual([]);
  });

  it('is not offered once its program is over', () => {
    const r = due();
    vi.setSystemTime((START + 601) * 1000);
    expect(reminders.offered).toEqual([]);
    reminders.watch(r);
    expect(player.osd).toBe('News has ended');
    expect(nav.focusChannel).toBeNull();
    vi.setSystemTime(START * 1000);
    expect(reminders.offered).toEqual([]);
  });
});
