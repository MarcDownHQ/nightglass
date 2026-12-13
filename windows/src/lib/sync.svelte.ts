import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { device } from './device.svelte';
import { t } from './i18n.svelte';
import type { LiveItem } from './models';
import { nav } from './nav.svelte';
import { options } from './options.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import {
  MAIN,
  asShown,
  asUploads,
  asViews,
  findChannel,
  heardView,
  isViaHost,
  missingViews,
  namesVia,
  opensAgainToShare,
  place,
  placedTiles,
  sameRef,
  streamRef,
  tidyCode,
  tileId,
  tileIndex,
  viaHost,
  type Placed,
  type Shown,
  type Shows,
  type StreamRef,
  type SyncStatus,
} from './sync';
import { displayName } from './theme';
import { DECODED } from './tileLayout';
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
  /** The host's views as this app last opened them. */
  private placed = $state.raw<Placed[]>([]);
  /** The host's channels that are not in this app's sources, nor passed on by the host. */
  readonly missing = $derived(namesVia(this.placed, 'none', (s) => displayName(s.name)));
  /** The host's channels that play here through the host. */
  readonly passedOn = $derived(namesVia(this.placed, 'host', (s) => displayName(s.name)));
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
          if (this.missing.length || this.passedOn.length) this.tried = null;
          this.mirror();
        });
      });
      $effect(() => {
        const share = options.restream;
        untrack(() => {
          if (!this.hosting) return;
          void invoke('sync_share', { share });
          if (share) void this.reshare();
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
    const missing = this.following ? missingViews(this.placed) : [];
    if (multiview.open) {
      return {
        views: multiview.shown.map((i) => {
          const item = multiview.tiles[i].item;
          return { id: tileId(i), stream: this.ref(item), follows: null, restream: isViaHost(item) };
        }),
        main: tileId(multiview.active),
        grid: { count: multiview.layout, arrangement: multiview.arrangement },
        missing,
      };
    }
    const host = this.following ? this.status?.host : null;
    const follows = host ? (heardView(host)?.id ?? null) : null;
    const item = player.current?.live ? player.current.item : undefined;
    return { views: [{ id: MAIN, stream: this.ref(item), follows, restream: isViaHost(item) }], main: MAIN, grid: null, missing };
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

  /** The channel the main player last played. */
  private playingId: string | undefined;

  /**
   * Another channel, or none, in the main player: a follower that did not open it for the host leaves its sync,
   * unless the app tuned it (a fallback to another feed) or multi-view took over.
   */
  private playing(item: LiveItem | undefined) {
    const automatic = !!item && item.id === store.fallingBack;
    store.fallingBack = null;
    const again = !!item && item.id === this.playingId;
    this.playingId = item?.id;
    if (this.following && !multiview.open && !this.opening && !automatic && !again && (!item || !this.opened.has(item.id))) this.desync();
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
    const status = { ...received, host: asShown(received.host), uploads: asUploads(received.uploads), restreamed: asViews(received.restreamed) };
    this.status = status;
    const started = status.state !== 'ended' && !store.together;
    store.together = status.state !== 'ended';
    if (status.role === 'follower' && (status.state === 'following' || status.state === 'outOfReach')) {
      this.driven = true;
      player.leaveLive();
    } else if (status.state === 'ended') this.release();
    this.mirror();
    if (started) void this.reshare();
  }

  /** The live channels opened before their views could be passed on, opened again so they can be. */
  private async reshare() {
    if (multiview.open) return multiview.reshare();
    const current = player.current;
    if (!current?.live || player.recording || !opensAgainToShare(current.item, current.shared, current.url.startsWith(DECODED))) return;
    const opened = await store.playable(current.item!).catch(() => null);
    if (opened) player.replace(opened);
  }

  /** A follower opens what the host shows, once for each change of it. */
  private mirror() {
    const s = this.status;
    if (s?.role !== 'follower' || s.state === 'desynced' || s.state === 'ended' || !s.host) return;
    const key = JSON.stringify([s.host, s.restreamed]);
    if (key === this.tried) return;
    this.tried = key;
    void this.open(s.host, s.restreamed);
  }

  /** The host's `view` through the host, when it passes it on. */
  private async passed(view: string, ref: StreamRef, restreamed: string[]): Promise<LiveItem | null> {
    if (!restreamed.includes(view)) return null;
    try {
      return viaHost(view, ref, await invoke<string>('sync_restream_url', { view }), t('via host'));
    } catch {
      return null;
    }
  }

  /** Opening what the host shows: the players change, not by the user. */
  private opening = false;
  private followRequest = 0;

  private async open(host: Shown, restreamed: string[]) {
    const items = store.sources.flatMap((source) => (store.catalogs[source.id]?.channels ?? []).map((channel) => ({ id: source.id + channel.id, source, channel })));
    const request = ++this.followRequest;
    const wanted = () => request === this.followRequest && this.following && this.status?.state !== 'desynced' && this.status?.state !== 'ended';
    this.opening = true;
    try {
      if (host.grid && device.form === 'desktop') await this.openTiles(host, items, restreamed, wanted);
      else await this.openMain(host, items, restreamed, wanted);
    } finally {
      if (request === this.followRequest) this.opening = false;
    }
    this.report();
  }

  private async openTiles(host: Shown, items: LiveItem[], restreamed: string[], wanted: () => boolean) {
    const placed = await Promise.all(
      placedTiles(host).map(async ({ index, stream }) => {
        const view = tileId(index);
        const own = stream ? findChannel(stream, items) : undefined;
        const passed = stream && !own ? await this.passed(view, stream, restreamed) : null;
        return { index, ...place(view, stream, own, passed) };
      }),
    );
    if (!wanted()) return;
    this.placed = placed;
    this.opened = new Map(placed.flatMap((p) => (p.item && p.stream ? [[p.item.id, p.stream] as const] : [])));
    const grid = host.grid!;
    await multiview.mirror(grid.count, grid.arrangement, placed, tileIndex(host.main));
  }

  private async openMain(host: Shown, items: LiveItem[], restreamed: string[], wanted: () => boolean) {
    if (multiview.open) await multiview.close('sync');
    if (!wanted()) return;
    const heard = heardView(host);
    const ref = heard?.stream;
    if (!heard || !ref) {
      this.placed = [];
      return;
    }
    const current = player.current?.live ? player.current.item : undefined;
    const own = current && !isViaHost(current) && sameRef(streamRef(current), ref) ? current : findChannel(ref, items);
    const placed = place(heard.id, ref, own, own ? null : await this.passed(heard.id, ref, restreamed));
    if (!wanted()) return;
    this.placed = [placed];
    const item = placed.item;
    if (!item) return;
    this.opened = new Map([[item.id, ref]]);
    if (current && item.id === current.id) return;
    if (!player.expanded) nav.section = 'live';
    const fullscreen = device.form !== 'desktop';
    if (placed.via !== 'host') return store.tune(item, { fullscreen, wanted });
    const playable = await store.playable(item);
    if (!wanted()) return;
    player.play(playable);
    if (fullscreen && !player.expanded) await player.expand();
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
    this.placed = [];
    void invoke('sync_desync', { desynced: false });
  }

  /** Starts hosting what plays: a code to share. */
  async host() {
    if (this.joining) return;
    this.reset();
    this.status = null;
    const shows = this.shows();
    this.told = JSON.stringify(shows);
    const status = await invoke<SyncStatus>('sync_host', { shows, share: options.restream });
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
    store.together = false;
    this.reset();
  }

  private reset() {
    this.followRequest++;
    this.opening = false;
    this.opened = new Map();
    this.tried = null;
    this.placed = [];
  }
}

export const sync = new Sync();
