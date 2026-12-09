import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { t } from './i18n.svelte';
import type { LiveItem } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { asStreamRef, findChannel, sameRef, streamRef, tidyCode, type StreamRef, type SyncStatus } from './sync';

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
  /** The host's channel is not in this app's sources. */
  missing = $state(false);
  /** The channel opened for the host, and the host's name for it. */
  private opened = $state.raw<{ id: string; ref: StreamRef } | null>(null);
  /** The host channel last opened, not opened again unless asked. */
  private tried: StreamRef | null = null;

  constructor() {
    void listen<SyncStatus>('sync', ({ payload }) => this.update(payload));
    void invoke<SyncStatus | null>('sync_status').then((s) => s && this.update(s));
    player.onUser = () => this.userActed();
    store.onFallback = (failed) => this.hostFeedFailed(failed);
    $effect.root(() => {
      $effect(() => {
        const current = player.current;
        untrack(() => this.playing(current?.live ? current.item : undefined));
      });
    });
  }

  get hosting(): boolean {
    return this.status?.role === 'host';
  }

  get following(): boolean {
    return this.status?.role === 'follower';
  }

  /** What this app reports it plays: the host's name for a channel opened for the host. */
  private ref(item: LiveItem | undefined): StreamRef | null {
    if (!item) return null;
    return this.opened?.id === item.id ? this.opened.ref : streamRef(item);
  }

  /** The host's feed failed here: true when it should stay on it rather than fall back to another feed. */
  private hostFeedFailed(failed: LiveItem): boolean {
    if (!this.following || this.status?.state === 'desynced' || this.status?.state === 'ended' || failed.id !== this.opened?.id) return false;
    player.error = 'Stream ended.';
    return true;
  }

  /** A follower on the host's feed, and that feed fails here. */
  get failing(): boolean {
    return this.following && !!player.error && !!player.current && player.current.id === this.opened?.id;
  }

  /** The host's feed, once more. */
  retry() {
    player.retry();
  }

  /**
   * Another channel, or none: a follower that did not open it for the host leaves its sync, unless the app
   * tuned it (a fallback to another feed).
   */
  private playing(item: LiveItem | undefined) {
    const automatic = !!item && item.id === store.fallingBack;
    store.fallingBack = null;
    if (this.following && !automatic && item?.id !== this.opened?.id) this.desync();
    this.report();
  }

  private report() {
    if (this.status) void invoke('sync_stream', { stream: this.ref(player.current?.live ? player.current.item : undefined) });
  }

  private update(received: SyncStatus) {
    const status = { ...received, stream: asStreamRef(received.stream) };
    this.status = status;
    if (status.role === 'follower' && (status.state === 'following' || status.state === 'outOfReach')) {
      this.driven = true;
      player.leaveLive();
    } else if (status.state === 'ended') this.release();
    if (status.role !== 'follower' || status.state === 'desynced' || status.state === 'ended') return;
    const host = status.stream;
    const item = player.current?.live ? player.current.item : undefined;
    if (!host) return;
    if (item && sameRef(host, this.ref(item))) {
      if (this.opened?.id !== item.id || JSON.stringify(this.opened.ref) !== JSON.stringify(host)) {
        this.opened = { id: item.id, ref: host };
        this.report();
      }
      return;
    }
    if (sameRef(host, this.tried)) return;
    this.tried = host;
    void this.open(host);
  }

  private async open(ref: StreamRef) {
    const items = store.sources.flatMap((source) => (store.catalogs[source.id]?.channels ?? []).map((channel) => ({ id: source.id + channel.id, source, channel })));
    const item = findChannel(ref, items);
    this.missing = !item;
    if (!item) return;
    this.opened = { id: item.id, ref };
    await store.tune(item);
    this.report();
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
    this.missing = false;
    void invoke('sync_desync', { desynced: false });
  }

  /** Starts hosting what plays: a code to share. */
  async host() {
    if (this.joining) return;
    this.reset();
    this.status = null;
    const status = await invoke<SyncStatus>('sync_host', { stream: this.ref(player.current?.item) });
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
      const status = await invoke<SyncStatus>('sync_join', { code: tidyCode(code), stream: this.ref(player.current?.item) });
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
    this.opened = null;
    this.tried = null;
    this.missing = false;
  }
}

export const sync = new Sync();
