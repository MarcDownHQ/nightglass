import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { t } from './i18n.svelte';
import { errorText, promptOf, refusal, troubleOf, Withdrawn } from './errors';
import { library } from './library.svelte';
import { prefs } from './prefs';
import type { LiveItem } from './models';
import { player, type Playable } from './player.svelte';
import { store } from './store.svelte';
import { tilesToShare } from './sync';
import { captionCorrection, initialSid, subtitleChoice } from './subtitles';
import { DECODED, decodedHeight, type Arrangement } from './tileLayout';
import type { Track } from './tracks';
import { dial, nav } from './nav.svelte';
import { locked, widevine } from './widevine.svelte';
import { hole, type HoleRect } from './video.svelte';

export interface Tile {
  item: LiveItem | null;
  loading: boolean;
  error: string | null;
  tracks: Track[];
  /** A subtitle track was picked by hand for this channel: the captions preference no longer overrides mpv. */
  subtitleChosen: boolean;
  /** The height its protected channel is decoded at; null for a stream mpv reads as it comes. */
  decoded: number | null;
  /** Opened letting its view be passed on; null until opened. */
  shared: boolean | null;
  /** The attempt it is waiting to make again after its stream failed, from 1; 0 when not reconnecting. */
  reconnecting: number;
}

type TileEvent = { tile: number } & (
  | { event: 'playback-restart' }
  | { event: 'end-file'; reason: string; error: string | null }
  | { event: 'property'; name: string; value: unknown }
  | { event: string }
);

const empty = (): Tile => ({ item: null, loading: false, error: null, tracks: [], subtitleChosen: false, decoded: null, shared: null, reconnecting: 0 });

/**
 * Two or four channels at once, each in its own mpv instance (Rust `tiles`). The main player stops
 * meanwhile; only the active tile is heard.
 */
class MultiView {
  open = $state(false);
  layout = $state<2 | 4>(prefs.json<2 | 4>('multiviewLayout', 4));
  arrangement = $state<Arrangement>(prefs.json<Arrangement>('multiviewArrangement', 'equal'));
  /** Indexed like the mpv instances, whatever their place in the grid. */
  tiles = $state<Tile[]>([empty(), empty(), empty(), empty()]);
  /** The tile at each place of the grid. */
  slots = $state([0, 1, 2, 3]);
  active = $state(0);
  aimed = $state<number | null>(null);
  target = $derived.by(() => {
    if (this.aimed !== null && this.shown.includes(this.aimed)) return this.aimed;
    return this.shown.find((i) => !this.tiles[i].item) ?? this.active;
  });
  /** Where each tile's video goes, in CSS pixels: holes in the page's backdrop. */
  rects = $state<(HoleRect | null)[]>([null, null, null, null]);

  constructor() {
    // The tiles outlive the page: after a reload, start from none.
    void invoke('tile_close', { index: null });
    void invoke('tiles_mode', { on: false });
    void listen<TileEvent>('tile', ({ payload }) => {
      const t = this.tiles[payload.tile];
      if (!t || this.sent[payload.tile] !== this.loads[payload.tile]) return;
      if (payload.event === 'playback-restart') {
        t.loading = false;
        t.reconnecting = 0;
        this.started[payload.tile] = true;
        this.retunes[payload.tile] = 0;
      } else if (payload.event === 'end-file' && 'reason' in payload && (payload.reason === 'error' || payload.reason === 'eof')) {
        this.failed(payload.tile, payload.error ?? 'Stream ended.');
      } else if (payload.event === 'property' && 'name' in payload && payload.name === 'track-list') {
        t.tracks = Array.isArray(payload.value) ? (payload.value as Track[]) : [];
        const sid = t.subtitleChosen ? null : captionCorrection(t.tracks, library.subtitles);
        if (sid !== null) void invoke('tile_set', { index: payload.tile, name: 'sid', value: String(sid) });
      }
    });
  }

  /** Called when the user changes the tiles: a channel, the layout, the order, or closing. */
  onUser: (() => void) | null = null;

  /** The channels on screen when multi-view last closed, back in their tiles when it opens again. */
  private kept: { items: (LiveItem | null)[]; slots: number[]; active: number } | null = null;

  /** Live and the grid keep separate selections, even if a tile is replaced or cleared. */
  private returnChannel: string | undefined;
  private closing: Promise<void> | null = null;

  private opening: Promise<void> | null = null;

  async show(item?: LiveItem) {
    if (player.moving) return;
    if (this.closing) await this.closing;
    if (!this.open) {
      this.opening ??= this.enter().finally(() => (this.opening = null));
      await this.opening;
    }
    if (item && !this.has(item)) this.add(item);
  }

  /** `index` alone, as long as it still shows `item`: it may have gone since its menu was opened. */
  async watchAlone(index: number, item: LiveItem) {
    if (this.tiles[index].item?.id !== item.id) return;
    const section = nav.section;
    await this.close('replace');
    if (nav.section !== section || nav.focusChannel || this.open) return;
    nav.section = 'live';
    await store.tune(item);
  }

  private async enter() {
    const playing = player.current?.live ? player.current.item : undefined;
    this.returnChannel = playing?.id;
    dial.cancel();
    player.stop();
    await invoke('tiles_mode', { on: true });
    this.open = true;
    this.restore();
    if (playing && !this.has(playing)) this.add(playing);
  }

  private has(item: LiveItem) {
    return this.shown.some((i) => this.tiles[i].item?.id === item.id);
  }

  private restore() {
    const kept = this.kept;
    this.kept = null;
    if (!kept) return;
    this.slots = kept.slots;
    const items = kept.items.map((item) => (item && store.has(item) ? item : null));
    items.forEach((item, i) => item && void this.load(i, item));
    this.active = items[kept.active] ? kept.active : Math.max(0, this.slots.find((i) => items[i]) ?? this.slots[0]);
  }

  async close(reason: 'navigate' | 'replace' | 'sync' = 'navigate') {
    if (this.opening) await this.opening;
    if (!this.open) return;
    if (this.closing) return this.closing;
    this.closing = this.leave(reason !== 'sync').finally(() => (this.closing = null));
    await this.closing;
    const id = this.returnChannel;
    this.returnChannel = undefined;
    if (reason !== 'navigate' || !id || nav.section !== 'live' || nav.focusChannel || player.current) return;
    // Resolve against the current source, including a manually chosen feed in a merged row.
    const row = store.lineup.find((c) => c.id === id || c.variants?.some((v) => v.id === id)) ?? store.channels.find((c) => c.id === id);
    const feed = row?.variants?.find((v) => v.id === id);
    if (row) await store.tune(feed ? { ...feed, variants: row.variants } : row);
  }

  private async leave(byUser: boolean) {
    if (byUser) this.onUser?.();
    this.kept = this.tiles.some((t) => t.item)
      ? { items: this.tiles.map((t) => $state.snapshot(t.item) as LiveItem | null), slots: [...this.slots], active: this.active }
      : null;
    for (let i = 0; i < 4; i++) {
      this.loads[i]++;
      clearTimeout(this.retryTimers[i]);
      this.hurry(i);
    }
    player.lingers(this.tiles[this.active].item?.source.id);
    this.tiles = [empty(), empty(), empty(), empty()];
    this.slots = [0, 1, 2, 3];
    this.rects = [null, null, null, null];
    this.pending.clear();
    // The preview may have exactly the same bounds as before. Re-place it after showing its native window.
    try {
      await Promise.allSettled(this.starting.values());
      await invoke('tile_close', { index: null });
    } catch (e) {
      console.warn('tile_close', e);
    }
    await invoke('tiles_mode', { on: false });
    hole.forget();
    // LiveView consumes the focus request as soon as it mounts.
    if (nav.focusChannel) this.returnChannel = undefined;
    this.open = false;
    this.aimed = null;
  }

  /** The tiles on screen, in the grid's order. */
  get shown() {
    return this.slots.slice(0, this.layout);
  }

  /** Into the first empty tile, or the active one when all are taken. */
  add(item: LiveItem) {
    this.aimed = null;
    this.pick(item);
  }

  aim(index: number) {
    this.aimed = index;
    void this.focus(index);
  }

  pick(item: LiveItem) {
    const index = this.target;
    this.aimed = null;
    void this.assign(index, item);
  }

  /** Tiles with a channel whose window is not playing yet: waiting for the tile to be laid out. */
  private pending = new Set<number>();
  /** What each tile's native player was last told to do. The next command waits for it: a late start would outlive a close. */
  private starting = new Map<number, Promise<void>>();

  private async tell(index: number, command: () => Promise<void>) {
    const before = this.starting.get(index);
    const work = before ? before.catch(() => {}).then(command) : command();
    this.starting.set(index, work);
    try {
      await work;
    } finally {
      if (this.starting.get(index) === work) this.starting.delete(index);
    }
  }

  /** The tiles waiting for their account. */
  private waiting = new Set<number>();

  /** A start still waiting for its account gives up, so that closing the tile does not wait for it. */
  private hurry(index: number) {
    if (this.waiting.has(index)) void invoke('tile_leaves', { index });
  }

  private silence(index: number) {
    this.hurry(index);
    return this.tell(index, () => invoke<void>('tile_close', { index }));
  }

  async assign(index: number, item: LiveItem) {
    if (!this.open || this.closing) return;
    // The grid may have lost this tile while protected content was being turned on.
    if (!this.shown.includes(index)) index = this.active;
    if (locked(item.channel)) return widevine.blocked(item.channel.name, () => void this.assign(index, item));
    this.onUser?.();
    await this.load(index, item);
  }

  /** Counts each tile's loads: a load overtaken by another, or by emptying the tile, does not reach mpv. */
  private loads = [0, 0, 0, 0];
  /** The load each tile's native player was given: what it says about an earlier one is not about this channel. */
  private sent = [0, 0, 0, 0];
  /** Each tile's channel has shown pictures since it was put there. */
  private started = [false, false, false, false];
  /** Each tile's attempts since it last played. */
  private retunes = [0, 0, 0, 0];
  /** The viewer asked again for a channel beyond what the account allows: it may allow more than it says. */
  private insisted = [false, false, false, false];
  private retryTimers: (ReturnType<typeof setTimeout> | undefined)[] = [undefined, undefined, undefined, undefined];

  private async load(index: number, item: LiveItem, again = false, insisted = false) {
    this.loads[index]++;
    clearTimeout(this.retryTimers[index]);
    if (!again) {
      this.started[index] = false;
      this.retunes[index] = 0;
      this.insisted[index] = insisted;
    }
    // The channel before this one must not go on under its name, heard or holding its connection.
    if (!again && this.tiles[index].item) void this.silence(index).catch((e) => console.warn('tile_close', e));
    const reconnecting = again ? this.tiles[index].reconnecting : 0;
    this.tiles[index] = { ...empty(), item, loading: true, reconnecting };
    if (!this.tiles.some((t, i) => i !== index && t.item)) this.active = index;
    this.pending.add(index);
    await this.start(index);
  }

  private async start(index: number) {
    const asked = this.physical(index);
    const item = this.tiles[index].item;
    if (!asked || !item || !this.pending.delete(index)) return;
    const load = this.loads[index];
    const others = this.tiles.filter((t, i) => i !== index && t.item?.source.id === item.source.id && !t.error && !this.pending.has(i)).length;
    const limit = store.limit(item.source.id);
    if (limit && others >= limit && !this.insisted[index] && !this.started[index]) {
      this.retunes[index] = Infinity;
      return this.failed(index, limit === 1 ? t('This account allows one stream at a time.') : t('This account allows {n} streams at a time.', { n: limit }));
    }
    try {
      await this.starting.get(index)?.catch(() => {});
      if (load !== this.loads[index]) return;
      const p = await store.playable(item, asked[3]);
      if (load === this.loads[index]) await this.play(index, p, asked);
    } catch (e) {
      this.refused(index, load, e);
    }
  }

  private refused(index: number, load: number, e: unknown) {
    if (load !== this.loads[index]) return;
    // Nothing a timer changes: gone, locked, or waiting for a sign-in.
    if (e instanceof Withdrawn || promptOf(e)) this.retunes[index] = Infinity;
    this.failed(index, errorText(e));
  }

  /** `p` in the tile's native player, found for a tile at `asked`. */
  private async play(index: number, p: Playable, asked: [number, number, number, number]) {
    const load = this.loads[index];
    // The tile may have moved while the stream was being found: its window opens where it is now.
    const rect = this.physical(index) ?? asked;
    const prefs = library.subtitles;
    const options = [`sid=${initialSid(prefs)}`, prefs.lang ? `slang=${prefs.lang}` : ''].filter(Boolean).join(',');
    this.sent[index] = load;
    let muted = this.silent(index);
    await this.tell(index, async () => {
      this.waiting.add(index);
      const opens = await invoke<boolean>('tile_opens', { index, url: p.url }).finally(() => this.waiting.delete(index));
      if (opens === false || load !== this.loads[index]) return;
      muted = this.silent(index);
      return invoke<void>('tile_play', { index, load: { url: p.url, headers: p.headers ?? {}, options, volume: library.outputVolume }, rect, muted });
    });
    if (load !== this.loads[index]) return;
    // The sound can have gone to another tile before this one had a player to be told.
    if (muted !== this.silent(index)) void this.applySound();
    this.tiles[index].decoded = p.url.startsWith(DECODED) ? decodedHeight(asked[3]) : null;
    this.tiles[index].shared = p.shared ?? null;
    const now = this.physical(index);
    if (now && now.join() !== rect.join()) this.follow(index, now);
  }

  /**
   * A tile's stream failed or dropped: tried again after 1, 2, 4… up to 30 s, for about two and a half minutes
   * once it played, a few seconds when it never did. Then its error shows, with a button to try again.
   */
  private failed(index: number, error: string) {
    const t = this.tiles[index];
    if (!t.item) return;
    // Turned away: one more try, as the server may still count the connection just lost.
    const delays = troubleOf(error) ? [4] : this.started[index] ? [1, 2, 4, 8, 15, 30, 30, 30] : [1, 2, 4];
    t.loading = false;
    if (this.retunes[index] >= delays.length) {
      t.reconnecting = 0;
      t.error = error;
      return;
    }
    const delay = delays[this.retunes[index]++];
    t.reconnecting = this.retunes[index];
    t.loading = true;
    t.error = null;
    const item = $state.snapshot(t.item) as LiveItem;
    const load = this.loads[index];
    clearTimeout(this.retryTimers[index]);
    this.retryTimers[index] = setTimeout(async () => {
      const wanted = () => this.open && load === this.loads[index] && this.tiles[index].item?.id === item.id;
      const why = wanted() && refusal(error) ? await this.taken(item, error) : null;
      if (!wanted()) return;
      if (!why) return void this.load(index, item, true);
      this.retunes[index] = Infinity;
      this.failed(index, why);
    }, delay * 1000);
  }

  /** Why asking again for a channel that was turned away is pointless, null when it may open. */
  private async taken(item: LiveItem, error: string): Promise<string | null> {
    try {
      return (await store.free(item.source)) ? null : 'HTTP 458: all connections in use';
    } catch (e) {
      return troubleOf(e) ? errorText(e) : error;
    }
  }

  /** A tile whose stream gave up: the same channel, from a fresh series of attempts. */
  retry(index: number) {
    const item = this.tiles[index]?.item;
    if (item) void this.load(index, $state.snapshot(item) as LiveItem, false, true);
  }

  async clear(index: number) {
    this.onUser?.();
    await this.empty(index);
  }

  private async empty(index: number) {
    this.loads[index]++;
    clearTimeout(this.retryTimers[index]);
    this.pending.delete(index);
    this.tiles[index] = empty();
    await this.silence(index);
  }

  /** Empties the tiles whose channel is no longer to be had. Not the user's doing. */
  drop(gone: (item: LiveItem) => boolean) {
    for (const [i, { item }] of this.tiles.entries()) if (item && gone(item)) void this.empty(i);
  }

  /** Showing pictures: until then its hole stays shut, or the desktop behind the window shows through. */
  playing(index: number) {
    const t = this.tiles[index];
    return !!t.item && !t.loading && !t.error;
  }

  /** The tile that is heard, unless the sound is off. */
  async focus(index: number) {
    this.active = index;
    await this.applySound();
  }

  /** The heard tile's speaker turns the sound off and on; another tile's makes it the heard one, sound on. */
  async toggleSound(index: number) {
    if (index === this.active) library.setVolume(library.volume, !library.muted);
    else {
      this.active = index;
      library.setVolume(library.volume, false);
    }
    await this.applySound();
  }

  /** The app's volume and mute, as the main player has them, on every tile. */
  async applySound() {
    await Promise.all(
      this.tiles.map((t, i) =>
        t.item
          ? Promise.all([invoke('tile_set', { index: i, name: 'volume', value: String(library.outputVolume) }), invoke('tile_mute', { index: i, muted: this.silent(i) })])
          : null,
      ),
    );
  }

  private silent(index: number) {
    return index !== this.active || library.muted;
  }

  /** Remembered as in the main player, for every next channel. */
  selectSubtitle(index: number, id: number | 'no') {
    const t = this.tiles[index];
    if (!t?.item) return;
    t.subtitleChosen = true;
    library.setSubtitles(subtitleChoice(t.tracks, id, library.subtitles));
    void invoke('tile_set', { index, name: 'sid', value: String(id) });
  }

  async setLayout(layout: 2 | 4) {
    this.onUser?.();
    this.layout = layout;
    prefs.setJson('multiviewLayout', layout);
    // Tiles that no longer fit stop.
    for (const i of this.slots.slice(layout)) if (this.tiles[i].item) await this.empty(i);
    if (!this.shown.includes(this.active)) await this.focus(this.slots[0]);
  }

  /** Two places of the grid trade tiles: their channels play on, their windows move. */
  swap(a: number, b: number) {
    if (Math.max(a, b) >= this.layout) return;
    this.onUser?.();
    const slots = [...this.slots];
    [slots[a], slots[b]] = [slots[b], slots[a]];
    this.slots = slots;
  }

  setArrangement(arrangement: Arrangement) {
    this.onUser?.();
    this.arrangement = arrangement;
    prefs.setJson('multiviewArrangement', arrangement);
  }

  /**
   * The tiles as a sync host shows them, `placed` in the grid's order, the sound on `active`'s. Tiles already
   * playing the right channel play on. The user's own layout preferences stay as they were. `wanted`: nothing newer is
   * to be shown.
   */
  async mirror(layout: 2 | 4, arrangement: Arrangement, placed: { index: number; item: LiveItem | null }[], active: number | null, wanted: () => boolean) {
    if (this.opening) await this.opening;
    if (this.closing) await this.closing;
    if (!wanted()) return;
    if (!this.open) {
      this.open = true;
      this.kept = null;
      player.stop();
      this.opening = invoke<void>('tiles_mode', { on: true }).finally(() => (this.opening = null));
      await this.opening;
      if (!wanted()) return;
    }
    this.layout = layout;
    this.arrangement = arrangement;
    const order = placed.map((p) => p.index);
    this.slots = [...order, ...[0, 1, 2, 3].filter((i) => !order.includes(i))];
    const work = [0, 1, 2, 3].map((i) => {
      const want = this.shown.includes(i) ? (placed.find((p) => p.index === i)?.item ?? null) : null;
      const { item } = this.tiles[i];
      if ((item?.id ?? null) === (want?.id ?? null) && item?.playback?.url === want?.playback?.url) return null;
      return want ? this.load(i, want) : this.empty(i);
    });
    // Not once they have loaded: the sound may be elsewhere by then.
    if (active !== null && this.shown.includes(active) && active !== this.active) work.push(this.focus(active));
    await Promise.all(work);
  }

  /** The tiles being found again to be passed on: which load, for which session. */
  private sharing = new Map<number, { load: number; session: number }>();

  /** The tiles opened before their views could be passed on, opened again so they can be, if still `wanted` by then. */
  reshare(session: number, wanted: () => boolean) {
    for (const i of tilesToShare(this.tiles, this.shown)) void this.share(i, session, wanted);
  }

  /** The picture stays until there is another to put in its place. */
  private async share(index: number, session: number, wanted: () => boolean) {
    const load = this.loads[index];
    const asked = this.physical(index);
    const under = this.sharing.get(index);
    if (!asked || (under?.load === load && under.session === session)) return;
    const item = $state.snapshot(this.tiles[index].item) as LiveItem;
    const mine = { load, session };
    this.sharing.set(index, mine);
    const p = await store.playable(item, asked[3]).catch(() => null);
    if (this.sharing.get(index) === mine) this.sharing.delete(index);
    if (!p || !wanted() || load !== this.loads[index]) return;
    const next = ++this.loads[index];
    clearTimeout(this.retryTimers[index]);
    this.tiles[index] = { ...empty(), item, loading: true };
    await this.play(index, p, asked).catch((e) => this.refused(index, next, e));
  }

  private scales: number[] = [];

  /** A tile's element moved or resized: its window follows. */
  place(index: number, rect: HoleRect | null) {
    if (this.closing) return;
    const old = this.rects[index];
    if (this.scales[index] === devicePixelRatio && old?.x === rect?.x && old?.y === rect?.y && old?.w === rect?.w && old?.h === rect?.h) return;
    this.scales[index] = devicePixelRatio;
    this.rects[index] = rect;
    const physical = this.physical(index);
    if (!physical || !this.tiles[index].item) return;
    if (this.pending.has(index)) void this.start(index);
    else if (!this.starting.has(index)) this.follow(index, physical);
  }

  /** The tile's window goes to `physical`, and a protected channel decoded for another size opens again. */
  private follow(index: number, physical: [number, number, number, number]) {
    void invoke('tile_rect', { index, rect: physical });
    const decoded = this.tiles[index].decoded;
    if (decoded !== null && decodedHeight(physical[3]) !== decoded) this.reopen(index);
  }

  private reopening = new Map<number, ReturnType<typeof setTimeout>>();

  /** A protected channel opens again at the height its tile's new size wants, once the tile stops changing. */
  private reopen(index: number) {
    clearTimeout(this.reopening.get(index));
    this.reopening.set(
      index,
      setTimeout(() => {
        this.reopening.delete(index);
        const t = this.tiles[index];
        const rect = this.physical(index);
        if (!this.open || !t.item || t.loading || t.decoded === null || !rect || decodedHeight(rect[3]) === t.decoded) return;
        t.loading = true;
        this.pending.add(index);
        void this.start(index);
      }, 800),
    );
  }

  private physical(index: number): [number, number, number, number] | null {
    const r = this.rects[index];
    if (!r) return null;
    const k = devicePixelRatio;
    return [Math.round(r.x * k), Math.round(r.y * k), Math.round(r.w * k), Math.round(r.h * k)];
  }
}

export const multiview = new MultiView();
