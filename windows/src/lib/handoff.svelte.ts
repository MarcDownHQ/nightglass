import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { findEpisode, findMovie, findPeerChannel, findSeries, findTiles, isSnapshot, positionNow, snapshot, type Snapshot } from './handoff';
import { ANDROID, t } from './i18n.svelte';
import { library } from './library.svelte';
import type { LiveItem, MovieItem, SeriesItem } from './models';
import { player } from './player.svelte';
import { prefs } from './prefs';
import { store } from './store.svelte';
import type { Arrangement } from './tileLayout';
import { multiview } from './tilesState.svelte';

export interface Device {
  id: string;
  name: string;
}

/** A paired device found playing: its snapshot, null once it stopped or left. */
export interface Offer {
  device: Device;
  snapshot: Snapshot | null;
}

/** At launch: carry on at once with what another device plays, offer it, or do neither. */
export type HandoffStart = 'auto' | 'ask' | 'off';

/** How long a launch waits for the other devices, and a look asked for by hand. */
const LOOK_AT_LAUNCH_MS = 8_000;
const LOOK_MS = 15_000;
/** What plays is told again this often, for its position. */
const REPORT_EVERY_MS = 5_000;

/** `handoff_pair_join`'s refusal (`PairError` in the sync crate), in the user's language. */
function pairError(said: string): string {
  const known = ['This is not a code.', 'Wrong code.', 'This code is not for pairing a device.', 'This is the same device.'];
  if (known.includes(said)) return t(said);
  return t('Could not connect: {error}', { error: said.replace(/^Could not connect: /, '') });
}

/** Every channel, film and series of every source, the hidden ones too: what the other device plays may be anywhere. */
function everything() {
  const channels: LiveItem[] = [];
  const movies: MovieItem[] = [];
  const series: SeriesItem[] = [];
  for (const source of store.sources) {
    const c = store.catalogs[source.id];
    for (const channel of c?.channels ?? []) channels.push({ id: source.id + channel.id, source, channel });
    for (const movie of c?.movies ?? []) movies.push({ id: source.id + movie.id, source, movie });
    for (const s of c?.series ?? []) series.push({ id: source.id + s.id, source, series: s });
  }
  return { channels, movies, series };
}

/** Handoff between one's own devices: pairing, telling them what plays here, carrying on with what they play. */
class Handoff {
  me = $state<Device | null>(null);
  peers = $state<Device[]>([]);
  start = $state<HandoffStart>(prefs.json<HandoffStart>('handoffStart', 'auto'));
  /** Another device carried on with what plays here: pause it here. */
  pauseHere = $state<boolean>(prefs.json('handoffPauseHere', true));
  /** Devices found playing, waiting for Continue or Dismiss. */
  offers = $state<Offer[]>([]);
  looking = $state(false);

  /** The Pair window. */
  pairOpen = $state(false);
  /** The code this device shows, while it waits for the other. */
  pairCode = $state<string | null>(null);
  joining = $state(false);
  pairError = $state<string | null>(null);
  /** The device just paired, said once in the Pair window. */
  paired = $state<Device | null>(null);

  constructor() {
    void listen<{ device: Device; snapshot: unknown }>('handoff-offer', ({ payload }) => this.offered(payload.device, payload.snapshot));
    void listen<Device>('handoff-taken', ({ payload }) => this.taken(payload));
    void listen<Device>('handoff-paired', ({ payload }) => {
      this.pairCode = null;
      this.paired = payload;
      void this.load();
    });
    void listen<string>('handoff-pair-failed', ({ payload }) => {
      this.pairCode = null;
      this.pairError = pairError(payload);
    });
    void this.load();
    $effect.root(() => {
      // What plays, and its pause, at once; its position with the next tick.
      $effect(() => {
        void player.current;
        void player.paused;
        void multiview.open;
        void multiview.tiles.map((tile) => tile.item);
        void multiview.layout;
        void multiview.active;
        untrack(() => this.report());
      });
    });
    setInterval(() => this.report(), REPORT_EVERY_MS);
  }

  async load() {
    try {
      const devices = await invoke<{ me: Device; peers: Device[] }>('handoff_devices');
      this.me = devices.me;
      this.peers = devices.peers;
    } catch (e) {
      console.warn(`handoff: ${e}`);
    }
  }

  setStart(start: HandoffStart) {
    this.start = start;
    prefs.setJson('handoffStart', start);
  }

  setPauseHere(on: boolean) {
    this.pauseHere = on;
    prefs.setJson('handoffPauseHere', on);
  }

  async rename(name: string) {
    if (!name.trim() || name.trim() === this.me?.name) return;
    await invoke('handoff_rename', { name });
    await this.load();
  }

  async forget(device: Device) {
    await invoke('handoff_forget', { id: device.id });
    await this.load();
  }

  /** What plays here, as a snapshot: nothing while the PiP or a replay plays something the others can't name. */
  private current(): Snapshot | null {
    const p = player.current;
    const tiles = multiview.open
      ? { layout: multiview.layout, arrangement: multiview.arrangement, active: multiview.active, items: multiview.tiles.map((tile) => tile.item) }
      : null;
    const playing = p ? { title: p.title, live: p.live ? p.item : undefined, vod: p.vod, time: player.time, paused: player.paused } : null;
    return snapshot(playing, tiles, Date.now());
  }

  private report() {
    if (!this.me || !this.peers.length) return;
    void invoke('handoff_playing', { snapshot: this.current() }).catch((e) => console.warn(`handoff: ${e}`));
  }

  /** A launch: carry on with what another device plays, as set. Waits for nothing when nothing is paired. */
  async lookAtLaunch() {
    await this.load();
    if (this.start === 'off' || !this.peers.length) return;
    await this.look(true);
  }

  /** Asks the paired devices what they play. `atLaunch` takes the only one at once when so set. */
  async look(atLaunch = false) {
    if (this.looking || !this.peers.length) return;
    this.looking = true;
    try {
      const found = await invoke<{ device: Device; snapshot: unknown }[]>('handoff_look', { waitMs: atLaunch ? LOOK_AT_LAUNCH_MS : LOOK_MS });
      const offers = found.filter((o) => isSnapshot(o.snapshot)) as Offer[];
      // Something started here meanwhile: that wins.
      if (atLaunch && (player.current || multiview.open)) return this.dismissAll();
      if (atLaunch && this.start === 'auto' && offers.length === 1) return this.take(offers[0].device);
      this.offers = offers;
      if (!atLaunch && !offers.length) player.notify(t('Nothing plays on your other devices'));
    } catch (e) {
      console.warn(`handoff: ${e}`);
    } finally {
      this.looking = false;
    }
  }

  private offered(device: Device, value: unknown) {
    const snapshot = isSnapshot(value) ? value : null;
    if (!snapshot) this.offers = this.offers.filter((o) => o.device.id !== device.id);
    else this.offers = this.offers.map((o) => (o.device.id === device.id ? { device, snapshot } : o));
  }

  /** Carries on here with what `device` plays; it hears so. */
  async take(device: Device) {
    this.offers = this.offers.filter((o) => o.device.id !== device.id);
    const value = await invoke<unknown>('handoff_take', { id: device.id });
    if (!isSnapshot(value)) return player.notify(t('{name} stopped playing', { name: device.name }));
    await this.open(value);
  }

  dismiss(device: Device) {
    this.offers = this.offers.filter((o) => o.device.id !== device.id);
    void invoke('handoff_dismiss', { id: device.id });
  }

  private dismissAll() {
    this.offers = [];
    void invoke('handoff_dismiss', { id: null });
  }

  /** Plays what the snapshot names, found in this device's own sources. */
  private async open(s: Snapshot) {
    const all = everything();
    const missing = () => player.notify(t('{title} is not in this device’s sources', { title: s.title }));
    if (s.multiview) {
      const found = findTiles(s.multiview.tiles, all.channels);
      const heard = found[s.multiview.active] ?? found.find(Boolean);
      if (!heard) return missing();
      // No multi-view here: the tile that was heard.
      if (ANDROID) {
        await store.tune(heard);
        return void player.expand();
      }
      await multiview.show();
      await multiview.setLayout(s.multiview.layout);
      multiview.setArrangement(s.multiview.arrangement as Arrangement);
      await Promise.all(found.map((item, i) => (item ? multiview.assign(i, item) : null)));
      return void multiview.focus(Math.min(found.indexOf(heard), s.multiview.layout - 1));
    }
    const main = s.main;
    if (!main) return;
    if (multiview.open) await multiview.close();
    if (main.kind === 'live') {
      const item = findPeerChannel(main.channel, all.channels);
      if (!item) return missing();
      await store.tune(item);
      return void player.expand();
    }
    const at = positionNow(main, s.at, Date.now());
    if (main.kind === 'movie') {
      const item = findMovie(main, all.movies);
      return item ? store.playMovie(item, false, at) : missing();
    }
    const series = findSeries({ provider: main.provider, ...main.series }, all.series);
    if (!series) return missing();
    const episodes = await store.episodes(series).catch(() => []);
    const episode = findEpisode(main.episode, episodes);
    if (!episode) return missing();
    await store.playEpisode(series, episode, episodes, false, at);
  }

  /** Another device carried on with what plays here. */
  private taken(device: Device) {
    player.notify(t('Continued on {name}', { name: device.name }));
    if (!this.pauseHere) return;
    if (multiview.open) {
      library.setVolume(library.volume, true);
      void multiview.applySound();
    } else if (player.current && !player.paused) {
      void invoke('mpv_set', { name: 'pause', value: 'yes' });
    }
  }

  // Pairing

  openPair() {
    this.pairOpen = true;
    this.pairError = null;
    this.paired = null;
  }

  closePair() {
    this.pairOpen = false;
    this.cancelCode();
  }

  /** Shows a code for the other device to type. */
  async showCode() {
    this.pairError = null;
    this.paired = null;
    try {
      this.pairCode = await invoke<string>('handoff_pair_start');
    } catch (e) {
      this.pairError = pairError(String(e));
    }
  }

  cancelCode() {
    if (this.pairCode) void invoke('handoff_pair_cancel');
    this.pairCode = null;
  }

  /** Types the code the other device shows. */
  async join(code: string) {
    this.cancelCode();
    this.joining = true;
    this.pairError = null;
    this.paired = null;
    try {
      this.paired = await invoke<Device>('handoff_pair_join', { code: code.trim().toLowerCase().split(/[\s-]+/).filter(Boolean).join('-') });
      await this.load();
    } catch (e) {
      this.pairError = pairError(String(e));
    } finally {
      this.joining = false;
    }
  }
}

export const handoff = new Handoff();
