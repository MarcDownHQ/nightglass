import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { ANDROID, t } from './i18n.svelte';
import type { LiveItem } from './models';
import { nav } from './nav.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import {
  MAIN,
  asShown,
  findChannel,
  heardView,
  placedTiles,
  sameRef,
  streamRef,
  tidyCode,
  tileId,
  tileIndex,
  type Shown,
  type Shows,
  type StreamRef,
  type SyncStatus,
} from './sync';
import { displayName } from './theme';
import { multiview } from './tilesState.svelte';

/** `sync_join`'s refusal (`JoinError` in the sync crate), in the user's language. */
function joinError(said: string): string {
  if (said === 'This is not a code.') return t('This is not a code.');
  if (said === 'Wrong code.') return t('Wrong code.');
  if (said === 'Nobody is waiting with this code.') return t('Nobody is waiting with this code.');
  if (said === 'This code is not for stream sync.') return t('This code is not for stream sync.');
  return t('Could not connect: {error}', { error: said.replace(/^Could not connect: /, '') });
}

/** Watching together: this app hosting a session or following another's. The engine runs in Rust. */
class Sync {
  status = $state<SyncStatus | null>(null);
  /** The Join window is open. */
  joinOpen = $state(false);
  joining = $state(false);
  joinError = $state<string | null>(null);
  /** The host's channels that are not in this app's sources. */
  missing = $state<string[]>([]);
  /** The host's name for each channel opened for it, by the app's channel id. */
  private opened = $state.raw<Map<string, StreamRef>>(new Map());
  /** What the host showed when last opened here: not opened again unless asked. */
  private tried: string | null = null;
  /** What was last told to the session. */
  private told = '';

  constructor() {
    void listen<SyncStatus>('sync', ({ payload }) => this.update(payload));
    void invoke<SyncStatus | null>('sync_status').then((s) => s && this.update(s));
    player.onUser = () => this.userActed();
    multiview.onUser = () => this.userActed();
    store.onFallback = (failed) => this.hostFeedFailed(failed);
    $effect.root(() => {
      $effect(() => {
        const current = player.current;
        untrack(() => this.playing(current?.live ? current.item : undefined));
      });
      $effect(() => {
        void [multiview.open, multiview.shown, multiview.tiles.map((t) => t.item?.id), multiview.active, multiview.layout, multiview.arrangement];
        untrack(() => this.report());
      });
      $effect(() => {
        void store.catalogs;
        untrack(() => {
          if (this.missing.length) this.tried = null;
          this.mirror();
        });
      });
    });
  }

  /** Something to share: a live channel, or multi-view. */
  get canHost(): boolean {
    return !this.following && (multiview.open || !!player.current?.live);
  }

  get hosting(): boolean {
    return this.status?.role === 'host';
  }

  get following(): boolean {
    return this.status?.role === 'follower';
  }

  /** What this app reports it plays: the host's name for a channel opened for the host. */
  private ref(item: LiveItem | null | undefined): StreamRef | null {
    if (!item) return null;
    return this.opened.get(item.id) ?? streamRef(item);
  }

  /** What this app shows: the tiles in the grid's order in multi-view, else the main player. */
  private shows(): Shows {
    if (multiview.open) {
      return {
        views: multiview.shown.map((i) => ({ id: tileId(i), stream: this.ref(multiview.tiles[i].item), follows: null })),
        main: tileId(multiview.active),
        grid: { count: multiview.layout, arrangement: multiview.arrangement },
      };
    }
    const host = this.following ? this.status?.host : null;
    const follows = host ? (heardView(host)?.id ?? null) : null;
    return { views: [{ id: MAIN, stream: this.ref(player.current?.live ? player.current.item : undefined), follows }], main: MAIN, grid: null };
  }

  /** The host's feed failed here: true when it should stay on it rather than fall back to another feed. */
  private hostFeedFailed(failed: LiveItem): boolean {
    if (!this.following || this.status?.state === 'desynced' || this.status?.state === 'ended' || !this.opened.has(failed.id)) return false;
    player.error = 'Stream ended.';
    return true;
  }

  /** A follower on the host's feeds, and one of them fails here. */
  get failing(): boolean {
    if (!this.following) return false;
    if (multiview.open) return this.failedTiles().length > 0;
    return !!player.error && !!player.current && this.opened.has(player.current.id);
  }

  private failedTiles(): number[] {
    return multiview.shown.filter((i) => {
      const t = multiview.tiles[i];
      return !!t.error && !!t.item && this.opened.has(t.item.id);
    });
  }

  /** The host's feeds, once more. */
  retry() {
    if (multiview.open) for (const i of this.failedTiles()) multiview.retry(i);
    else player.retry();
  }

  /**
   * Another channel, or none, in the main player: a follower that did not open it for the host leaves its sync,
   * unless the app tuned it (a fallback to another feed) or multi-view took over.
   */
  private playing(item: LiveItem | undefined) {
    const automatic = !!item && item.id === store.fallingBack;
    store.fallingBack = null;
    if (this.following && !multiview.open && !this.opening && !automatic && (!item || !this.opened.has(item.id))) this.desync();
    this.report();
  }

  private report() {
    if (!this.status) return;
    const shows = this.shows();
    const told = JSON.stringify(shows);
    if (told === this.told) return;
    this.told = told;
    void invoke('sync_views', { shows });
  }

  private update(received: SyncStatus) {
    const status = { ...received, host: asShown(received.host) };
    this.status = status;
    if (status.role === 'follower' && (status.state === 'following' || status.state === 'outOfReach')) {
      this.driven = true;
      player.leaveLive();
    } else if (status.state === 'ended') this.release();
    this.mirror();
  }

  /** A follower opens what the host shows, once for each change of it. */
  private mirror() {
    const s = this.status;
    if (s?.role !== 'follower' || s.state === 'desynced' || s.state === 'ended' || !s.host) return;
    const key = JSON.stringify(s.host);
    if (key === this.tried) return;
    this.tried = key;
    void this.open(s.host);
  }

  /** Opening what the host shows: the players change, not by the user. */
  private opening = false;

  private async open(host: Shown) {
    const items = store.sources.flatMap((source) => (store.catalogs[source.id]?.channels ?? []).map((channel) => ({ id: source.id + channel.id, source, channel })));
    this.opening = true;
    try {
      if (host.grid && !ANDROID) await this.openTiles(host, items);
      else await this.openMain(host, items);
    } finally {
      this.opening = false;
    }
    this.report();
  }

  private async openTiles(host: Shown, items: LiveItem[]) {
    const placed = placedTiles(host).map(({ index, stream }) => ({ index, stream, item: stream ? (findChannel(stream, items) ?? null) : null }));
    this.missing = placed.flatMap((p) => (p.stream && !p.item ? [displayName(p.stream.name)] : []));
    this.opened = new Map(placed.flatMap((p) => (p.item && p.stream ? [[p.item.id, p.stream] as const] : [])));
    const grid = host.grid!;
    await multiview.mirror(grid.count, grid.arrangement, placed, tileIndex(host.main));
  }

  private async openMain(host: Shown, items: LiveItem[]) {
    if (multiview.open) await multiview.close(false);
    const ref = heardView(host)?.stream;
    if (!ref) {
      this.missing = [];
      return;
    }
    const current = player.current?.live ? player.current.item : undefined;
    const item = current && sameRef(streamRef(current), ref) ? current : findChannel(ref, items);
    this.missing = item ? [] : [displayName(ref.name)];
    if (!item) return;
    this.opened = new Map([[item.id, ref]]);
    if (item === current) return;
    if (!player.expanded) nav.section = 'live';
    await store.tune(item);
  }

  private userActed() {
    if (this.following) this.desync();
  }

  private desync() {
    if (this.status?.state === 'desynced' || this.status?.state === 'ended') return;
    void invoke('sync_desync', { desynced: true });
  }

  /** A follower: back with the host, on its channel. */
  resync() {
    this.tried = null;
    this.missing = [];
    void invoke('sync_desync', { desynced: false });
  }

  /** Starts hosting what plays: a code to share. */
  async host() {
    if (this.joining) return;
    this.reset();
    this.status = null;
    const shows = this.shows();
    this.told = JSON.stringify(shows);
    const status = await invoke<SyncStatus>('sync_host', { shows });
    if (!this.status) this.update(status);
  }

  /** A host whose code was guessed at: another code. */
  renew() {
    void invoke('sync_renew');
  }

  /** Counts the joins: a cancelled one's answer is not shown. */
  private attempt = 0;

  async join(code: string) {
    const attempt = ++this.attempt;
    this.joining = true;
    this.joinError = null;
    this.reset();
    try {
      this.status = null;
      const shows = this.shows();
      this.told = JSON.stringify(shows);
      const status = await invoke<SyncStatus>('sync_join', { code: tidyCode(code), shows });
      if (attempt !== this.attempt) return;
      if (!this.status) this.update(status);
      this.joinOpen = false;
    } catch (e) {
      if (attempt === this.attempt) this.joinError = joinError(String(e));
    } finally {
      if (attempt === this.attempt) this.joining = false;
    }
  }

  /** Gives up a join still waiting for its host. */
  cancelJoin() {
    this.attempt++;
    this.joining = false;
    void invoke('sync_stop');
  }

  /** The player was moved by the host: where live is, it learns again. */
  private driven = false;

  private release() {
    if (this.driven) player.leaveLive(true);
    this.driven = false;
  }

  /** Ends hosting, or leaves the host. */
  stop() {
    this.release();
    void invoke('sync_stop');
    this.status = null;
    this.reset();
  }

  private reset() {
    this.opened = new Map();
    this.tried = null;
    this.missing = [];
  }
}

export const sync = new Sync();
