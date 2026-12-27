import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { device } from './device.svelte';
import { Withdrawn } from './errors';
import { plural, t } from './i18n.svelte';
import type { LiveItem, Playback } from './models';
import { nav } from './nav.svelte';
import { options } from './options.svelte';
import { player } from './player.svelte';
import { playPrompt } from './playPrompt.svelte';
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
  passesOn,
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
  type SentStatus,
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

/** How long what the host stopped passing on stays, in milliseconds. */
const WITHDRAWN_AFTER = 5_000;

/** Watching together: this app hosting a session or following another's. The engine runs in Rust. */
class Sync {
  status = $state<SyncStatus | null>(null);
  /** The Join window is open. */
  joinOpen = $state(false);
  docked = $state(false);
  /** The card over the picture is folded into a pill. */
  folded = $state(false);
  joining = $state(false);
  joinError = $state<string | null>(null);
  /** The host's views as this app last opened them. */
  private placed = $state.raw<Placed[]>([]);
  /** The host's channels that are not in this app's sources, nor passed on by the host. */
  readonly missing = $derived(namesVia(this.placed, 'none', (s) => displayName(s.name)));
  /** The host's channels that play here through the host. */
  readonly passedOn = $derived(this.status?.state === 'ended' ? [] : namesVia(this.placed, 'host', (s) => displayName(s.name)));
  /** The host's channel in the main player, or on its way there. */
  private main = $state.raw<LiveItem | null>(null);
  /** The host's name for each channel opened for it, by the app's channel id. */
  private opened = $state.raw<Map<string, StreamRef>>(new Map());
  /** Every channel opened for the host in this session, by id. */
  private readonly brought = new Set<string>();
  /** What the host shows now is being opened. */
  private arriving = $state(false);
  /** What the host showed when last opened here: not opened again unless asked. */
  private tried: string | null = null;
  /** What was last told to the session. */
  private told = '';

  constructor() {
    void listen<SentStatus>('sync', ({ payload }) => this.hear(payload));
    void invoke<SentStatus | null>('sync_status').then((s) => s && this.hear(s));
    player.onUser = () => this.userActed();
    player.onRetry = () => this.past || this.again;
    multiview.onUser = () => this.userActed();
    store.onFallback = (failed) => this.hostFeedFailed(failed);
    store.relay = (item) => this.relay(item);
    $effect.root(() => {
      $effect(() => {
        const current = player.current;
        untrack(() => {
          // A refused channel in the place of one that had given up is only there to be tried again.
          if (current && !current.url) this.report();
          else this.playing(current?.live ? current.item : undefined);
        });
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
        void playPrompt.key;
        const { picking } = this;
        untrack(() => this.picked(picking));
      });
      $effect(() => {
        // The host's next channel was refused while the one before it is being tuned again.
        if (this.past && player.reconnecting && player.refused && player.refused === this.main?.id) untrack(() => player.giveWay());
      });
      $effect(() => {
        if (!this.stale) return;
        untrack(() => {
          this.withdrawn = true;
          player.stop();
        });
      });
      $effect(() => {
        // A tile still opening when the session started was asked for unshared.
        void multiview.tiles.map((t) => t.shared);
        untrack(() => {
          if (store.together && multiview.open) void this.reshare();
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
    return !this.following && (multiview.open || (!!player.current?.live && !player.stopped));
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
    const item = player.current?.live && player.current.url ? player.current.item : undefined;
    return { views: [{ id: MAIN, stream: this.ref(item), follows, restream: isViaHost(item) }], main: MAIN, grid: null, missing };
  }

  /** The host's feed failed here: true when it should stay on it rather than fall back to another feed. */
  private hostFeedFailed(failed: LiveItem): boolean {
    if (!this.following || this.status?.state === 'desynced' || this.status?.state === 'ended' || !this.opened.has(failed.id)) return false;
    player.refuse('Stream ended.');
    return true;
  }

  /** Where a follower stands with its host, in words. */
  get standing(): string {
    const s = this.status;
    if (!s) return '';
    if (s.state === 'ended') return s.reason === 'hostLeft' ? t('The host ended the sync') : t('Connection to the host lost');
    if (s.state === 'desynced') return t('Out of sync');
    if (this.failing) return t("The host's feed does not play here");
    if (s.state === 'outOfReach') return t('Out of reach');
    if (s.state === 'following') return !multiview.open && player.loading ? t('Catching up with the host…') : t('In sync with the host');
    if (this.missing.length) return t('Not in your sources: {name}', { name: this.missing.join(', ') });
    return s.host?.views.some((v) => v.stream) ? t('Catching up with the host…') : t('Waiting for the host…');
  }

  /** The session in a few words: the code while it waits for viewers, then how many there are, or where a follower stands. */
  get summary(): string {
    const s = this.status;
    if (s?.role !== 'host') return this.standing;
    return s.followers || !s.code ? plural(s.followers, '{n} viewer', '{n} viewers') : s.code;
  }

  /** A follower on the host's feeds, and one of them fails here, or was refused while what played before goes on. */
  get failing(): boolean {
    if (!this.led) return false;
    if (multiview.open) return this.failedTiles().length > 0;
    const { main } = this;
    // What the host shows now is not tried while the guest's own choice opens.
    if (this.picking && player.refused !== main?.id) return false;
    return !!main && !store.opening(main.id) && (!!player.error || player.current?.id !== main.id);
  }

  /** Why the host's channel was refused, while another one plays. */
  get refusal(): string | null {
    return this.failing && !multiview.open && player.refused === this.main?.id ? player.refusal : null;
  }

  /** The host decides what plays here. */
  private get led(): boolean {
    return this.following && !this.apart && this.status?.state !== 'desynced' && this.status?.state !== 'ended';
  }

  private failedTiles(): number[] {
    return multiview.shown.filter((i) => {
      const t = multiview.tiles[i];
      return !!t.error && !!t.item && this.opened.has(t.item.id);
    });
  }

  /** The channel that fails is the player's own: its Retry answers for the session too. */
  get playersToo(): boolean {
    return !multiview.open && !!player.failed && player.current?.id === this.main?.id;
  }

  /** The host's feeds, once more. */
  retry() {
    if (!this.failing) return;
    if (multiview.open) for (const i of this.failedTiles()) multiview.retry(i);
    else if (player.current?.id === this.main?.id) player.retry();
    else {
      this.tried = null;
      this.mirror();
    }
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
    // The same channel, or still none.
    const again = item?.id === this.playingId && (!!item || !player.current);
    const { withdrawn } = this;
    this.withdrawn = false;
    this.playingId = item?.id;
    if (!multiview.open && !automatic && !again && !(withdrawn && !item) && (!item || !this.opened.has(item.id))) this.desync();
    this.report();
  }

  /** The main player stopped because the host's channel is no longer to be had, not by the user. */
  private withdrawn = false;

  /** The user is choosing something else than what the host shows: until it plays or is given up, the host waits. */
  private get picking(): boolean {
    const key = store.choosing;
    return key !== null && key !== store.fallingBack;
  }

  /** The host has `ref` in the picture that is heard, and this app follows. */
  private leads(ref: StreamRef | null): boolean {
    const host = this.led ? this.status?.host : null;
    return !!host && !(host.grid && device.form === 'desktop') && sameRef(heardView(host)?.stream, ref);
  }

  /** What had been played when the user started choosing. */
  private before: number | null = null;

  /** Going back to the host clears the player's own message about the choice it refused: it is said again. */
  private repeat(denied: string | null) {
    if (!denied) return;
    player.accept();
    player.notify(denied, 5000);
  }

  /** A choice that played leaves the sync, even when it is what played already, unless the host shows it too; one given up is back with the host. */
  private picked(picking: boolean) {
    if (picking) {
      this.before ??= player.plays;
      // Its error is the user's to see, even if the host once had that channel.
      this.brought.delete(store.choosing!);
      return;
    }
    const { before } = this;
    this.before = null;
    let denied: string | null = null;
    if (before !== null) {
      const { current } = player;
      if (player.plays !== before && this.status?.host?.views.some((v) => v.stream) && !this.leads(this.ref(current?.item))) this.desync();
      this.tried = null;
      denied = player.denied;
    }
    this.mirror(denied);
    // A choice under way when the session started was asked for unshared, or leaves the channel before it unshared.
    if (playPrompt.key === null && store.together) void this.reshare();
  }

  private report() {
    if (!this.status) return;
    const shows = this.shows();
    const told = JSON.stringify(shows);
    if (told === this.told) return;
    this.told = told;
    void invoke('sync_views', { shows });
  }

  /** A session this page did not start was running before it was loaded again. */
  private hear(sent: SentStatus) {
    this.attempt ||= sent.session;
    if (sent.session === this.attempt) this.update(sent);
  }

  private update(received: SyncStatus) {
    const status = { ...received, host: asShown(received.host), uploads: asUploads(received.uploads), restreamed: asViews(received.restreamed) };
    this.status = status;
    const started = status.state !== 'ended' && !store.together;
    store.together = status.state !== 'ended';
    if (status.role === 'follower' && (status.state === 'following' || status.state === 'outOfReach')) {
      this.driven = true;
      player.leaveLive();
    } else if (status.state === 'ended') {
      this.release();
      // First what was asked again for the host: given up, it is a failed channel like the others.
      store.lapse();
      this.retire();
    }
    // Joining is a choice too, made after the one still opening.
    if (started && status.role === 'follower') playPrompt.dismiss();
    // The host's next channel first: it takes the place of what was still opening, which says nothing then.
    this.mirror();
    if (this.led) this.withdraw();
    store.lapse();
    if (started) void this.reshare();
  }

  /** The live channels opened before their views could be passed on, opened again so they can be. */
  private async reshare() {
    const { session } = this;
    if (multiview.open) return multiview.reshare(session, () => session === this.session && store.together);
    const { current, generation } = player;
    const { request } = playPrompt;
    if (!current?.live || player.recording || playPrompt.key || !opensAgainToShare(current.item, current.shared, current.url.startsWith(DECODED))) return;
    const opened = await store.playable(current.item!).catch(() => null);
    // Another choice, a stop or a recording since then comes first.
    if (opened && session === this.session && store.together && player.generation === generation && player.current && playPrompt.wanted(request) && !player.recording) player.replace(opened);
  }

  /** The channel in the player was opened for the host and has stopped. */
  private get dead(): boolean {
    const { current } = player;
    return !!current?.live && player.stopped && this.brought.has(current.id);
  }

  /** What the player holds was the host's, and the host shows something else now: that is on its way, and a Retry changes nothing. */
  private get past(): boolean {
    const { current } = player;
    return this.led && !!current?.live && this.brought.has(current.id) && !this.leads(this.ref(current.item));
  }

  /** Tries the host's channel again for the host, whoever opened it first: what the host does meanwhile comes first. */
  private get again(): (() => Promise<void>) | null {
    const item = player.current?.item;
    const ref = this.ref(item);
    if (!item || !this.leads(ref)) return null;
    return () => store.tune(item, { wanted: () => this.leads(ref), led: true });
  }

  /** A channel of the host that gave up here, and that the host left since: nothing to try again. */
  private get stale(): boolean {
    return this.dead && this.past && !this.arriving && store.pending === null;
  }

  /** The host's channels went with the session: nothing answers at their addresses any more. */
  private retire() {
    this.kept();
    multiview.drop(isViaHost);
    const item = (player.current ?? player.unopened)?.item;
    if (!item || !(isViaHost(item) || this.dead)) return;
    this.withdrawn = !!player.current;
    player.stop(store.pending !== null && store.pending !== item.id);
  }

  /** The channel in the player that the host no longer passes on. */
  private get orphan(): string | null {
    const item = (player.current ?? player.unopened)?.item;
    return item && isViaHost(item) && !passesOn(this.status, item) ? item.id : null;
  }

  private leaving: { id: string; timer: ReturnType<typeof setTimeout> } | null = null;

  private kept() {
    clearTimeout(this.leaving?.timer);
    this.leaving = null;
  }

  /** The host stopped passing on what plays here. It may pass it on again in a moment, as when it changes channel. */
  private withdraw() {
    const { orphan } = this;
    if (orphan === (this.leaving?.id ?? null)) return;
    this.kept();
    if (orphan === null) return;
    const timer = setTimeout(() => {
      this.leaving = null;
      if (!this.apart && this.orphan === orphan) this.retire();
    }, WITHDRAWN_AFTER);
    this.leaving = { id: orphan, timer };
  }

  /** Where `item`, which comes through the host, plays now. */
  private async relay(item: LiveItem): Promise<Playback> {
    const url = passesOn(this.status, item) ? await invoke<string>('sync_restream_url', { view: item.channel.id }) : null;
    if (url === null || !passesOn(this.status, item)) throw new Withdrawn(t('The host no longer passes this on.'));
    return { url, headers: {} };
  }

  /** A follower opens what the host shows, once for each change of it. `denied`: why the user's own choice was refused just before. */
  private mirror(denied: string | null = null) {
    const s = this.status;
    if (!s?.host || !this.led) return;
    const key = JSON.stringify([s.host, s.restreamed]);
    if (key === this.tried || this.picking) return;
    this.tried = key;
    void this.open(s.host, s.restreamed, denied);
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

  private followRequest = 0;

  private async open(host: Shown, restreamed: string[], denied: string | null) {
    const items = store.sources.flatMap((source) => (store.catalogs[source.id]?.channels ?? []).map((channel) => ({ id: source.id + channel.id, source, channel })));
    const request = ++this.followRequest;
    // The user's own choice, still opening, is not undone by the host's: it leaves the sync if it plays.
    const wanted = () => request === this.followRequest && this.led && !this.picking;
    this.arriving = true;
    try {
      if (host.grid && device.form === 'desktop') await this.openTiles(host, items, restreamed, denied, wanted);
      else await this.openMain(host, items, restreamed, denied, wanted);
    } finally {
      if (request === this.followRequest) this.arriving = false;
    }
    this.report();
  }

  private async openTiles(host: Shown, items: LiveItem[], restreamed: string[], denied: string | null, wanted: () => boolean) {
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
    this.main = null;
    this.opened = new Map(placed.flatMap((p) => (p.item && p.stream ? [[p.item.id, p.stream] as const] : [])));
    const grid = host.grid!;
    this.repeat(denied);
    await multiview.mirror(grid.count, grid.arrangement, placed, tileIndex(host.main), wanted);
    if (!this.following || this.status?.state === 'ended') this.retire();
  }

  private async openMain(host: Shown, items: LiveItem[], restreamed: string[], denied: string | null, wanted: () => boolean) {
    if (multiview.open) await multiview.close('sync');
    if (!wanted()) return;
    const heard = heardView(host);
    const ref = heard?.stream;
    if (!heard || !ref) {
      this.placed = [];
      this.main = null;
      return this.withdraw();
    }
    const current = player.current?.live ? player.current.item : undefined;
    const own = current && !isViaHost(current) && sameRef(streamRef(current), ref) ? current : findChannel(ref, items);
    const placed = place(heard.id, ref, own, own ? null : await this.passed(heard.id, ref, restreamed));
    if (!wanted()) return;
    this.placed = [placed];
    const item = placed.item;
    this.main = item;
    if (!item) return this.withdraw();
    this.opened = new Map([[item.id, ref]]);
    this.brought.add(item.id);
    if (current && item.id === current.id) return this.renewed(item, wanted);
    if (!isViaHost(item) && store.opening(item.id)) return;
    if (!player.expanded) nav.section = 'live';
    this.repeat(denied);
    await store.tune(item, { fullscreen: device.form !== 'desktop', wanted: () => !this.picking && this.leads(ref), led: true });
  }

  /** `item` plays already: opened again only when the host passes it on at another address. */
  private async renewed(item: LiveItem, wanted: () => boolean) {
    const { generation } = player;
    if (!item.playback || player.current?.url === item.playback.url) return;
    const playable = await store.playable(item).catch(() => null);
    if (playable && wanted() && player.generation === generation) player.replace(playable);
  }

  private userActed() {
    this.desync();
  }

  /** Told to leave the host, until the status says so: what the host does meanwhile is not followed. */
  private apart = $state(false);

  private desync() {
    if (!this.led) return;
    this.apart = true;
    store.lapse();
    void invoke('sync_desync', { desynced: true });
  }

  /** A follower: back with the host, on its channel. */
  resync() {
    this.tried = null;
    this.placed = [];
    this.apart = false;
    this.before = null;
    playPrompt.cancel();
    void invoke('sync_desync', { desynced: false });
  }

  /** Starts hosting what plays: a code to share. */
  async host() {
    if (this.joining) return;
    const attempt = ++this.attempt;
    while (this.stopping) await this.stopping;
    if (attempt !== this.attempt) return;
    this.status = null;
    this.reset();
    const shows = this.shows();
    this.told = JSON.stringify(shows);
    const status = await invoke<SentStatus>('sync_host', { session: attempt, shows, share: options.restream }).catch((e) => {
      if (attempt === this.attempt) throw e;
    });
    if (status && attempt === this.attempt && !this.status) this.update(status);
  }

  /** A host whose code was guessed at: another code. */
  renew() {
    void invoke('sync_renew');
  }

  /** Numbers what was started or stopped: the answers and events of what was given up are not shown. */
  private attempt = 0;
  /** The native side is stopping: the next session starts after that, or it would be stopped too. */
  private stopping: Promise<unknown> | null = null;

  private quit() {
    this.attempt++;
    this.joining = false;
    const stopping = invoke('sync_stop').catch(() => {}).finally(() => {
      if (this.stopping === stopping) this.stopping = null;
    });
    this.stopping = stopping;
  }

  /** Not while a session is on: joining ends it before the code is known to be good. */
  async join(code: string) {
    if (this.status && this.status.state !== 'ended') return;
    const attempt = ++this.attempt;
    this.joining = true;
    this.joinError = null;
    this.reset();
    try {
      while (this.stopping) await this.stopping;
      if (attempt !== this.attempt) return;
      this.status = null;
      const shows = this.shows();
      this.told = JSON.stringify(shows);
      const status = await invoke<SentStatus>('sync_join', { session: attempt, code: tidyCode(code), shows });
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
    if (this.status) this.stop();
    else this.quit();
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
    this.quit();
    this.status = null;
    store.together = false;
    store.lapse();
    this.reset();
  }

  /** Counts the sessions: an answer for one that is over changes nothing. */
  private session = 0;

  private reset() {
    this.session++;
    this.apart = false;
    this.before = null;
    this.retire();
    this.followRequest++;
    this.arriving = false;
    this.opened = new Map();
    this.brought.clear();
    this.tried = null;
    this.placed = [];
    this.main = null;
  }
}

export const sync = new Sync();
