import { MOBILE } from './platform';
import { MAC, t } from './i18n.svelte';
import { errorText, friendly, promptOf, refusal, troubleOf, Withdrawn } from './errors';
import { displayName } from './theme';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { untrack } from 'svelte';
import { prefs } from './prefs';
import { library, WATCHED } from './library.svelte';
import { chapterAt, nextChapter, previousChapter } from './chapters';
import type { Chapter, LiveItem, Playback } from './models';
import { captionCorrection, initialSid, subtitleChoice } from './subtitles';
import { pairIds, pickedPair, qualityLabel, videoQualities, type Track, type TrackPair } from './tracks';
import { dial } from './nav.svelte';
import { playPrompt } from './playPrompt.svelte';
import { onlineSubs } from './onlineSubtitles.svelte';
import { hole } from './video.svelte';

type VideoVariant = Track & { group?: number };

/** What the player is showing. */
export interface Playable {
  id: string;
  title: string;
  subtitle: string;
  url: string;
  headers?: Record<string, string>;
  drm?: Playback['drm'];
  tracks?: Playback['tracks'];
  live: boolean;
  media?: import('./handoff').Media;
  /** The id of the source it comes from, for what was refused before its `media` was known. */
  source?: string;
  /** A transferred stream cannot automatically retry or fall back on refusal. */
  transferred?: boolean;
  number?: number;
  /** The channel, for live TV: zapping and now/next. */
  item?: LiveItem;
  /** Seconds to start at: where a film was left. */
  start?: number;
  /** Films and episodes: the position as it plays, then once more at the end or on stop. */
  onprogress?: (time: number, duration: number, final: boolean) => void;
  /** Live TV: another feed of the same channel, tried when this one fails. */
  fallback?: (error?: string | null) => void | boolean;
  /** Live TV: the same channel as its source gives it now, for the app's own attempts. */
  fresh?: () => Promise<Playable>;
  /** Asks for its address again, for a retry; a film goes on from `from`. */
  reopen?: (from?: number, automatic?: boolean) => Promise<void>;
  /** Whether the account has a connection left, asked once the provider turned this away. Absent when nothing can tell. */
  free?: () => Promise<boolean>;
  /** Asked for but never opened: how a retry asks for it again. */
  again?: () => Promise<unknown>;
  /** The next episode, offered in the HUD and played when this one ends. */
  next?: { title: string; play: () => void };
  /** Films and episodes: sorted by start. */
  chapters?: Chapter[];
  /** Live TV: opened letting its view be passed on. */
  shared?: boolean;
}

type MpvEvent =
  | { event: 'property'; name: string; value: unknown; absolute?: number }
  | { event: 'end-file'; reason: string; error: string | null }
  | { event: 'file-loaded' }
  | { event: 'playback-restart' };

const win = getCurrentWindow();

/** A live stream stuck buffering this long is as good as dropped. */
const STALL = 20_000;
/** How long a provider may go on counting the connection of a stream that stopped. */
const LINGERS = 10_000;
/** Before asking again for a stream refused meanwhile: refusals less than two seconds apart get an address blocked. */
const FREEING = 4_000;
/** Presses closer than this make one jump in a film: each one outside the buffer closes a connection and opens another. */
const GATHER = 400;
/** A live stream that played this long without buffering is steady again: its next drop gets every attempt. */
const STEADY = 10_000;
/** The last chapter's title when it is the end credits, in the languages of the app. */
const CREDITS = /credits|outro|ending|g[ée]n[ée]rique/i;
/** Without such a chapter, the credits are taken to be the last seconds. */
const CREDITS_LAST = 60;

export interface MoveSettings {
  audio?: string;
  subtitles?: string;
}

function sourceOf(p: Playable | null) {
  return p?.source ?? (p?.item ?? p?.media?.item)?.source.id;
}

/** The film or series `p` belongs to, whose audio and subtitles are remembered together. */
function titleOf(p: Playable | null) {
  return p?.media?.kind === 'movie' || p?.media?.kind === 'episode' ? p.media.item.id : undefined;
}

function trackLanguage(lang:unknown) {
  return typeof lang==='string' && /^[a-zA-Z0-9-]{2,18}$/.test(lang) ? lang.toLowerCase() : undefined;
}

class Player {
  current = $state<Playable | null>(null);
  expanded = $state(false);
  /** Load sent, no picture yet. */
  loading = $state(false);
  paused = $state(false);
  buffering = $state(false);
  time = $state(0);
  duration = $state(0);
  seekable = $state(!MOBILE);
  width = $state(0);
  height = $state(0);
  private nativeTracks = $state<Track[]>([]);
  tracks = $derived(onlineSubs.tracks(this.nativeTracks));
  error = $state<string | null>(null);
  /** End of what the cache holds, in the timeline of `time`: on live TV, the live edge. */
  cacheTime = $state(0);
  /** Start of what the cache holds: how far back the picture can go. */
  cacheStart = $state(0);
  /** Live HLS with `EXT-X-PROGRAM-DATE-TIME`: the picture's time on the broadcaster's clock, in ms since the epoch. */
  absoluteTime = $state<number | null>(null);
  /** The file a recording goes to, while it records. */
  recording = $state<string | null>(null);
  /** Picture in picture: the video in its own small window above the others, the app free behind it. */
  pip = $state(false);
  /** A short message over the picture: the volume as it changes. */
  osd = $state<string | null>(null);
  private osdTimer: ReturnType<typeof setTimeout> | undefined;
  private started = $state(false);
  private quality = $state<number | 'auto'>('auto');
  /** A subtitle track was picked by hand in this file: the captions preference no longer overrides mpv. */
  private subtitleChosen = false;
  /** The title's remembered audio and subtitles, until this file shows both or the viewer picks. */
  private pair: TrackPair | undefined;
  private retunes = 0;
  /** Live TV dropped and is being tuned again: the attempt number, 0 otherwise. */
  reconnecting = $state(0);
  private retryTimer: ReturnType<typeof setTimeout> | undefined;
  private stallTimer: ReturnType<typeof setTimeout> | undefined;
  private steadyTimer: ReturnType<typeof setTimeout> | undefined;
  private onOnline: (() => void) | null = null;
  private wasFullscreen = false;
  /** Called when the user pauses or moves the picture (not when the app does). */
  onUser: (() => void) | null = null;
  /** Asked before a Retry: true when there is nothing to try again, or what to do in its place. */
  onRetry: (() => true | (() => Promise<void>) | null) | null = null;

  constructor() {
    void listen<MpvEvent>('mpv', ({ payload }) => this.handle(payload));
    // mpv outlives the page: after a reload, start from silence rather than an orphan stream.
    void invoke('mpv_command', { args: ['stop'] });
    void this.applyVolume();
    void this.applyLanguages();
    // The PiP window outlives the page too.
    void invoke('pip_close');
    void listen<'pause' | 'expand' | 'retry'>('pip-action', ({ payload }) => (payload === 'pause' ? this.togglePause() : payload === 'retry' ? this.retry() : void this.expand()));
    void listen('pip-closed', () => {
      // Back in the main window, the video's place must be sent again.
      hole.forget();
      this.pip = false;
    });
  }

  private resumeTracks: MoveSettings | undefined;
  private resumeDelay = 0;
  private moveTimer?: ReturnType<typeof setTimeout>;

  private clearMove() {
    clearTimeout(this.moveTimer);
    this.moveTimer = undefined;
    this.resumeDelay = 0;
    this.resumeTracks = undefined;
  }

  moveSettings(): MoveSettings {
    const selected = (type:string) => this.tracks.find(track => track.type === type && track.selected);
    const sub = selected('sub');
    return { audio: trackLanguage(selected('audio')?.lang), subtitles: sub ? trackLanguage(sub.lang) : 'off' };
  }

  /** Match languages against the destination's tracks. Keep its saved defaults and volume. */
  restoreMove(settings: MoveSettings | undefined, position:number) {
    this.resumeTracks = {audio:trackLanguage(settings?.audio), subtitles:trackLanguage(settings?.subtitles)};
    this.resumeDelay = this.current?.live ? position : 0;
    if (this.started) this.applyMove();
  }

  private applyMove() {
    if (!this.resumeTracks && !this.resumeDelay) return;
    this.moveTimer ??= setTimeout(() => {
      if (this.resumeDelay) this.notify(t('Live buffer unavailable. Joined live.'), 4000);
      this.clearMove();
    }, 4000);
    if (this.resumeDelay && this.seekable && this.liveEdge - this.cacheStart >= this.resumeDelay) {
      this.seekTo(this.liveEdge - this.resumeDelay);
    }
    const settings = this.resumeTracks;
    if (!settings || !this.tracks.length) return;
    for (const [type, lang] of [['audio', settings.audio], ['sub', settings.subtitles]] as const) {
      if (!lang) continue;
      const track = this.nativeTracks.find(tr => tr.type === type && trackLanguage(tr.lang) === lang);
      const value = type === 'sub' && lang === 'off' ? 'no' : track?.id;
      if (value === undefined) continue;
      if (type === 'sub') this.subtitleChosen = true;
      this.pair = undefined;
      settings[type === 'sub' ? 'subtitles' : 'audio'] = undefined;
      void invoke('mpv_set', { name: type === 'sub' ? 'sid' : 'aid', value: String(value) }).catch(() => {});
    }
  }

  get livePosition() { return this.current?.live ? this.behind : Math.max(0, this.time); }

  get signal(): number {
    if (this.error) return 0;
    if (this.loading || this.buffering) return 2;
    if (this.paused) return 4;
    return this.current ? 5 : 1;
  }

  get audioTracks() {
    return this.tracks.filter((t) => t.type === 'audio');
  }

  get qualityOptions(): { id: number | 'auto'; name: string; selected: boolean }[] {
    const video = videoQualities(this.tracks);
    if (video.length < 2) return [];
    return [
      { id: 'auto' as const, name: t('Auto'), selected: this.quality === 'auto' },
      ...video.map((tr) => ({
        id: tr.id,
        name: qualityLabel(tr) || t('Track {n}', { n: tr.id }),
        selected: this.quality === tr.id,
      })),
    ];
  }

  /** Those that start before the end, once the duration is known: seeking past it would end the film. */
  get chapters(): Chapter[] {
    const all = this.current?.chapters ?? [];
    return this.duration > 0 ? all.filter((c) => c.start < this.duration) : all;
  }

  /** The index of the chapter playing, -1 before the first or without chapters. */
  get chapter(): number {
    return chapterAt(this.chapters, this.time);
  }

  /** The offer of the next episode was closed, for this episode. */
  private nextDismissed = $state(false);

  /** The next episode, to offer over the credits: never before this one counts as watched. */
  get upNext(): Playable['next'] {
    const next = this.current?.next;
    if (!next || this.nextDismissed || this.loading || this.error || !(this.duration > 0)) return undefined;
    const last = this.chapters.at(-1);
    const credits = last && CREDITS.test(last.title) ? last.start : this.duration - CREDITS_LAST;
    return this.time >= Math.max(credits, this.duration * WATCHED) ? next : undefined;
  }

  /** The credits go on without the offer. The next episode still follows them. */
  dismissNext() {
    this.nextDismissed = true;
  }

  /** To the previous or the next chapter. */
  seekChapter(delta: -1 | 1) {
    const to = delta < 0 ? previousChapter(this.chapters, this.time) : nextChapter(this.chapters, this.time);
    if (to) this.seekTo(to.start);
  }

  /** Live TV behind its live edge, in seconds: after a pause or a rewind. */
  get behind(): number {
    if (!this.current?.live || !this.started || this.atLive || this.stopped) return 0;
    return this.lag > 3 ? this.lag : 0;
  }

  /** Following live: no pause or rewind since the stream started or went back to live. */
  private atLive = $state(true);
  /**
   * Live at second 0 of the clock, in the timeline of `time`: the closest to live the stream was followed. The cache
   * alone cannot tell, as it grows a segment at a time.
   */
  private zero = -Infinity;
  /** The furthest the cache ran ahead of the picture while following live. */
  private ahead = 0;
  /** How far live is ahead of the picture, moved by a second at least so that the time shown stays still. */
  private lag = $state(0);

  /** Where following live would play now, within what the cache holds. */
  private edge(): number {
    const live = this.zero + Date.now() / 1000;
    return Number.isFinite(live) && live <= this.cacheTime ? live : this.cacheTime - this.ahead;
  }

  private trackEdge() {
    if (!this.current?.live || this.cacheTime <= 0) return;
    if (this.atLive && this.started) {
      const now = Date.now() / 1000;
      this.zero = Math.max(this.zero, this.time - now);
      // Not on the way back to live, where the picture is still behind.
      if (this.zero + now - this.time < 3) this.ahead = Math.max(this.ahead, this.cacheTime - this.time);
    }
    const lag = this.atLive ? 0 : Math.max(0, this.edge() - this.time);
    if (Math.abs(lag - this.lag) >= 1 || !lag) this.lag = lag;
  }

  private forgetEdge() {
    this.zero = -Infinity;
    this.ahead = this.lag = 0;
  }

  moving = $state(false);
  generation = $state(0);
  private opening: Promise<unknown> | undefined;

  /** Counts what was played: the same thing chosen twice counts twice. */
  plays = 0;

  /** `restart`: from the start even when it already plays. `automatic`: the app's choice, which leaves what was refused before it as it is. */
  play(p: Playable, restart = false, automatic = false) {
    if (this.moving) return;
    this.plays++;
    if (p.id === this.current?.id && !this.error && !this.ended && !this.current.again && !restart) return this.accept();
    this.cancelReconnect();
    this.report(true);
    void this.stopRecording();
    if (this.started) this.lingers(sourceOf(this.current));
    if (p.live) prefs.set('movedAway', null);
    this.current = p;
    this.retunes = 0;
    if (!automatic) this.accept();
    this.load(p);
  }

  /** `id` from the start, when it is what plays. */
  restart(id: string): boolean {
    if (this.current?.id !== id || !this.startOver()) return false;
    if (this.paused) this.togglePause();
    return true;
  }

  /** What plays, from its start: a choice like another, which one still opening must not undo. */
  startOver(): boolean {
    if (!this.started || !this.seekable || this.ended || this.error) return false;
    playPrompt.cancel();
    dial.cancel();
    this.settle();
    this.accept();
    this.seekTo(0);
    return true;
  }

  /** `p`, the channel playing opened anew, in its place: not a change of channel, nor an answer to what was asked for since. */
  replace(p: Playable) {
    if (p.id !== this.current?.id) return;
    this.cancelReconnect();
    this.current = p;
    this.retunes = 0;
    this.load(p);
  }

  private load(p: Playable) {
    const generation = ++this.generation;
    const opened = this.current;
    this.clearMove();
    this.dropJump();
    this.nativeTracks = [];
    onlineSubs.start(p.media);
    this.error = null;
    this.broke = null;
    this.ended = false;
    this.nextDismissed = false;
    this.loading = true;
    this.buffering = false;
    this.started = false;
    // A player already buffering says nothing when it opens the next attempt: this one is watched from here.
    if (this.reconnecting) this.watchStall(p);
    this.quality = 'auto';
    this.subtitleChosen = false;
    const title = titleOf(p);
    this.pair = title ? library.trackPair(title) : undefined;
    this.time = 0;
    this.absoluteTime = null;
    this.cacheTime = 0;
    this.cacheStart = 0;
    this.forgetEdge();
    this.atLive = true;
    this.duration = 0;
    this.seekable = !MOBILE;
    // Per-file options: the start position and the subtitle choice must not carry over to the next file.
    const options = [p.start ? `start=${Math.floor(p.start)}` : '', 'vid=auto', 'aid=auto', `sid=${initialSid(library.subtitles)}`].filter(Boolean).join(',');
    this.opening = invoke('mpv_play', { url: p.url, headers: p.headers ?? {}, options, drm: p.drm, tracks: p.tracks }).catch((e) => {
      if (opened && this.current === opened && this.generation === generation) this.fail(String(e));
    });
  }

  /** The source of the last stream that stopped, whose connection the provider may still count. */
  private left: { source?: string; at: number } = { at: -Infinity };
  /** Refused, most likely because of the stream before it: waiting for its connection to be free. */
  freeing = $state(false);

  /** A stream of `source` just stopped, here or in multi-view. */
  lingers(source: string | undefined) {
    this.left = { source, at: Date.now() };
  }

  /** Refused right after another stream of its source: asked for once more, when the account says a connection is free. */
  private waitFree(p: Playable, error: string | null): boolean {
    const { source, at } = this.left;
    if (this.started || this.reconnecting || p.transferred || !source || source !== sourceOf(p) || Date.now() - at > LINGERS || !refusal(error)) return false;
    this.left = { at: -Infinity };
    this.cancelTimers();
    this.freeing = this.loading = true;
    this.retryTimer = setTimeout(() => {
      void this.free(p).then((why) => {
        if (this.current !== p || !this.freeing) return;
        this.freeing = false;
        if (!why) this.load(p);
        else if (p.live) this.dropped(p, why, false);
        else this.fail(why);
      });
    }, FREEING);
    return true;
  }

  /** Why asking for `p` again is pointless, null when it may open. */
  private async free(p: Playable): Promise<string | null> {
    try {
      return (await p.free?.()) === false ? 'HTTP 458: all connections in use' : null;
    } catch (e) {
      return errorText(e);
    }
  }

  /** Tells the film or episode where it is; `final` when it stops being played. */
  private report(final: boolean) {
    const p = this.current;
    if (p?.onprogress && this.started && this.duration > 0) p.onprogress(this.time, this.duration, final);
  }

  /** No reconnect, stale provider prompt or next episode may revive this session. */
  async releaseForMove() {
    const current = this.current;
    if (!current || this.moving || this.recording || this.loading || this.error || playPrompt.key) throw Error('Busy');
    this.clearMove();
    this.moving = true;
    if (current.live) prefs.set('movedAway', '1');
    this.cancelReconnect();
    this.dropJump();
    this.report(true);
    playPrompt.cancel();
    const generation = this.generation;
    this.current = null;
    this.nativeTracks = [];
    onlineSubs.start();
    this.absoluteTime = null;
    try {
      await this.opening;
      await invoke('stop_for_move', { url: current.url });
      if (this.generation !== generation || this.current) throw Error('Playback changed');
    } catch (e) {
      await invoke('mpv_command', { args: ['stop'] }).catch(() => {});
      throw e;
    } finally {
      try {
        if (this.pip) await invoke('pip_close').catch(() => {});
        await this.leaveFullscreen().catch(() => {});
      } finally {
        this.moving = false;
      }
    }
  }

  /** `opening`: what is being opened still opens. */
  stop(opening = false) {
    this.clearMove();
    this.dropJump();
    if (!opening) playPrompt.cancel();
    this.cancelReconnect();
    this.report(true);
    void this.stopRecording();
    void invoke('mpv_command', { args: ['stop'] });
    if (this.started) this.lingers(sourceOf(this.current));
    this.current = null;
    this.unopened = null;
    this.loading = false;
    this.error = null;
    this.ended = false;
    dial.cancel();
    this.accept();
    this.settle();
    this.nativeTracks = [];
    onlineSubs.start();
    this.absoluteTime = null;
    void (this.pip ? invoke('pip_close') : this.leaveFullscreen());
  }

  /** Fullscreen playback: the whole screen, unless the window already filled it. On macOS, the whole window:
   * its fullscreen is a separate Space taking over the screen. */
  async expand() {
    if (this.pip) {
      await invoke('pip_close');
      await win.setFocus();
    }
    if (!this.current || this.expanded) return;
    const filled = MOBILE || (await win.isFullscreen());
    if (!this.current || this.expanded) return;
    this.wasFullscreen = filled;
    this.expanded = true;
    if (!this.wasFullscreen && !MAC) await win.setFullscreen(true);
  }

  /** Back to the list: live TV keeps playing in the preview, a movie stops. */
  async collapse() {
    if (this.current && !this.current.live) this.stop();
    else await this.leaveFullscreen();
  }

  /** A phone can keep playing a film in its floating strip. */
  async minimize() {
    await this.leaveFullscreen();
  }

  private async leaveFullscreen() {
    if (!this.expanded) return;
    this.expanded = false;
    if (!this.wasFullscreen && !MAC) await win.setFullscreen(false);
  }

  /** Again, after an error: a film goes on from where it broke off. */
  retry() {
    const instead = this.onRetry?.();
    if (instead === true) return;
    const p = this.current;
    if (!p) return void this.unopened?.again?.();
    this.cancelReconnect();
    this.retunes = 0;
    if (!p.live && this.started) p.start = this.time;
    const again = instead ?? p.again ?? (p.reopen && (() => p.reopen!(p.start)));
    if (!again) {
      this.accept();
      return this.load(p);
    }
    this.broke = this.error;
    this.error = null;
    this.loading = true;
    const attempt = again();
    const { request } = playPrompt;
    void attempt.finally(() => {
      // Whatever was asked for meanwhile, the same channel included, says what happens next.
      if (this.current === p && this.loading && playPrompt.wanted(request)) this.fail(this.broke);
    });
  }

  /**
   * A live stream that played and dropped (or stalled) is tuned again after 1, 2, 4… up to 30 s, for
   * about two and a half minutes; offline, it waits for the network to come back. False when it gave up.
   */
  private reconnect(p: Playable, refused = false): boolean {
    if (p.transferred) return false;
    const delays = [1, 2, 4, 8, 15, 30, 30, 30];
    if (this.retunes >= delays.length) return false;
    const delay = refused ? FREEING / 1000 : delays[this.retunes];
    this.retunes++;
    if (!this.reconnecting) this.sake = this.onRetry?.() ?? null;
    this.reconnecting = this.retunes;
    this.loading = true;
    this.error = null;
    this.cancelTimers();
    const go = () => {
      this.onOnline = null;
      if (this.current === p) void this.reload(p, refused);
    };
    if (!navigator.onLine) {
      this.onOnline = go;
      addEventListener('online', go, { once: true });
    } else this.retryTimer = setTimeout(go, delay * 1000);
    return true;
  }

  /** What `onRetry` answered when the signal was lost: a session over since then is not signed in for. */
  private sake: ReturnType<NonNullable<Player['onRetry']>> = null;

  /** The next attempt at `p`, at the address its source gives now. */
  private async reload(p: Playable, refused = false) {
    const attempt = this.retunes;
    const waiting = () => this.current === p && this.retunes === attempt && this.reconnecting > 0;
    if (refused) {
      const why = await this.free(p);
      if (!waiting()) return;
      if (why) return this.dropped(p, why, false);
    }
    if (!p.fresh) return this.load(p);
    this.watchStall(p);
    try {
      const { url, headers, drm, tracks, shared } = await p.fresh();
      if (!waiting()) return;
      Object.assign(p, { url, headers, drm, tracks, shared });
      this.load(p);
    } catch (e) {
      if (!waiting()) return;
      if (promptOf(e) && p.reopen && !playPrompt.key) {
        this.cancelReconnect();
        this.ended = true;
        const instead = this.onRetry?.() || this.sake;
        if (!instead) return void p.reopen(undefined, true);
        if (instead !== true) void instead();
        if (playPrompt.key !== p.id) this.fail(t('The provider asks you to sign in again.'));
      } else this.dropped(p, errorText(e), !(e instanceof Withdrawn));
    }
  }

  private cancelTimers() {
    clearTimeout(this.retryTimer);
    clearTimeout(this.stallTimer);
    clearTimeout(this.steadyTimer);
    if (this.onOnline) removeEventListener('online', this.onOnline);
    this.onOnline = null;
  }

  /** A live stream dropped, or stuck for `STALL`: tune again, then try another feed, then give up. */
  private dropped(p: Playable, error: string | null, retry: boolean) {
    // Refused after a drop: one more try, as the server may still count the connection just lost.
    const refused = refusal(error);
    if (retry && !((refused || troubleOf(error)?.kind === 'missing') && this.retunes > 1) && this.reconnect(p, refused)) return;
    this.cancelReconnect();
    this.ended = true;
    this.broke = error;
    if (!p.transferred && p.fallback && p.fallback(error) !== false) return;
    this.fail(error);
  }

  /** Why the stream of `current` ended, until another takes over. */
  private broke: string | null = null;

  /** A film or episode over, whose successor is being opened. */
  get finished(): boolean {
    return this.ended && !this.error && !!this.current && !this.current.live;
  }

  /** Something else is opening, or waits for an answer. */
  pending = () => playPrompt.key !== null;

  /** What was to take over from an ended stream will not: a channel says why it ended, a film leaves. */
  abandoned() {
    if (!this.current || !this.ended || this.error) return;
    if (this.current.live || this.broke) this.fail(this.broke);
    else this.stop();
  }

  /** The stream of `current` gave up: the picture is gone, whatever `error` says about a later request. */
  private ended = $state(false);

  /** Nothing plays until a retry or another choice. A refused channel can leave the previous one playing. */
  get stopped(): boolean {
    return !!this.error && this.ended;
  }

  private fail(error: string | null) {
    this.ended = true;
    this.refuse(error ?? 'Stream ended.');
  }

  /** The channel last asked for and refused while another one plays: zapping goes on from it. */
  refused = $state<string | null>(null);
  refusal = $state<string | null>(null);

  /** Why the user's last choice could not be opened, until something else is asked for. */
  denied: string | null = null;

  /** Something plays or nothing is asked for any more: the refusal before it is over, and so is its message. */
  accept() {
    if (this.refusal && this.osd === this.refusal) this.osd = null;
    this.refusal = null;
    this.refused = null;
    this.turned = null;
  }

  /** What `refused` is about, to take the place of a stream not waited for any more. */
  private turned: (() => void) | null = null;

  /** Stops tuning `current` again: what was refused since the signal was lost takes its place, with its error and its retry. */
  giveWay() {
    const { turned } = this;
    if (!turned || !this.reconnecting) return;
    this.cancelReconnect();
    void invoke('mpv_command', { args: ['stop'] });
    this.ended = true;
    this.accept();
    turned();
  }

  /** A menu, the channels or the lock has the screen: floating cards and reminders wait. */
  get reserved(): boolean {
    return this.holds > 0;
  }
  private holds = $state(0);

  /** Reserves the screen until the function returned is called. */
  reserve(): () => void {
    untrack(() => this.holds++);
    let held = true;
    return () => {
      if (held) this.holds--;
      held = false;
    };
  }

  /** What was refused while nothing played. */
  unopened = $state<Playable | null>(null);

  /** What to say while there is no picture yet. */
  get awaited(): string {
    if (this.freeing) return t('Waiting for your provider to free the connection…');
    return this.reconnecting ? t('Signal lost: reconnecting (attempt {n})…', { n: this.reconnecting }) : t('Loading {name}…', { name: displayName(playPrompt.waiting ?? this.current?.title ?? '') });
  }

  /** The error, until what was asked for since is slow enough to be named instead. */
  get failed(): string | null {
    return playPrompt.waiting ? null : this.error;
  }

  /** The error with the name of what it is about, for a screen that does not show it. */
  get failure(): string | null {
    if (!this.error) return null;
    const title = (this.current ?? this.unopened)?.title;
    return title ? `${displayName(title)} · ${friendly(this.error)}` : friendly(this.error);
  }

  /**
   * Something asked for could not be opened. A stream that plays goes on, and a message names what was refused.
   * A stream that gave up leaves its place to `asked`, so that the error and its retry are about the same channel.
   * `asker` when something else than the user asked for it, and says so itself: the refusal lasts as long as it answers true.
   * `automatic`: the app's choice, and what was refused before it lasts as long as it did.
   */
  refuse(error: string, asked?: Playable, asker: (() => boolean) | null = null, automatic = false) {
    this.settle();
    if (asked) {
      if (!automatic) this.asker = asker;
      const why = `${displayName(asked.title)} · ${friendly(error)}`;
      if (this.current && !this.ended) {
        this.refused = asked.id;
        this.turned = () => this.refuse(error, asked, asker);
        if (asker) this.refusal = why;
        else this.deny(why);
        return;
      }
      if (!asker) this.denied = why;
    }
    if (asked && this.current) {
      this.cancelReconnect();
      this.report(true);
      void this.stopRecording();
      this.current = asked;
      this.time = 0;
      this.duration = 0;
    }
    if (this.ended) this.loading = false;
    this.unopened = (!this.current && asked) || null;
    this.error = error;
    this.failures++;
  }

  private asker: (() => boolean) | null = null;

  /** What was refused is no longer asked for: its error and its retry go too. */
  lapse() {
    if (!this.asker || this.asker()) return;
    this.asker = null;
    this.accept();
    if (this.current || !this.unopened) return;
    this.error = null;
    this.unopened = null;
  }

  /** Counts the errors: the same one twice is said twice. */
  failures = $state(0);

  /** Says the error where the player does not show it, until something plays. */
  announce() {
    if (this.failure) this.deny(this.failure);
  }

  /** Why something could not be opened, until something plays or is asked for. */
  deny(why: string) {
    this.denied = why;
    this.refusal = why;
    this.notify(why, 5000);
  }

  private watchStall(p: Playable) {
    clearTimeout(this.stallTimer);
    this.stallTimer = setTimeout(() => {
      if (this.current === p) this.dropped(p, null, true);
    }, STALL);
  }

  /** A stream that shows a few pictures and stops again must run out of attempts, not start over each time. */
  private watchSteady() {
    clearTimeout(this.steadyTimer);
    if (this.current?.live && this.started && !this.buffering) this.steadyTimer = setTimeout(() => (this.retunes = 0), STEADY);
  }

  private cancelReconnect() {
    this.cancelTimers();
    this.freeing = false;
    this.reconnecting = 0;
  }

  togglePause() {
    if (this.stopped) return;
    this.onUser?.();
    if (this.current) void invoke('mpv_command', { args: ['cycle', 'pause'] });
  }

  /** Set while `time` shows where a jump leads, until the player is told. */
  private jump: ReturnType<typeof setTimeout> | undefined;

  private dropJump() {
    clearTimeout(this.jump);
    this.jump = undefined;
  }

  /** A film's presses add up on the time shown, then make one seek. */
  private gather(by: number) {
    const to = Math.max(0, this.time + by);
    this.time = this.duration > 0 ? Math.min(to, this.duration) : to;
    this.dropJump();
    const jump = setTimeout(async () => {
      if (!this.ended) await invoke('mpv_command', { args: ['seek', String(this.time), 'absolute+exact'] }).catch(() => {});
      if (this.jump === jump) this.jump = undefined;
    }, GATHER);
    this.jump = jump;
  }

  /** Films: anywhere. Live TV: within what the cache holds, never past the live edge. */
  seek(by: number) {
    this.resumeDelay = 0;
    if (!this.current || this.stopped) return;
    this.onUser?.();
    // Without `exact`, mpv lands on the next keyframe, which can be 10 s further.
    // Before the first position is known, only the player can tell where from.
    if (!this.current.live && (this.jump || (this.started && this.time > 0))) this.gather(by);
    else if (!this.current.live) void invoke('mpv_command', { args: ['seek', String(by), 'relative+exact'] });
    else if (by < 0 || this.behind > 0) {
      const step = Math.min(by, this.behind);
      // A rewind leaves live; catching all the way up comes back to it.
      this.atLive = by > 0 && step >= this.behind;
      void invoke('mpv_command', { args: ['seek', String(step), 'relative'] });
    }
  }

  /**
   * Live TV moved by a sync rather than following live: behind it until back to live. `forget` drops the live edge
   * learnt meanwhile, which may hold the sync's jumps.
   */
  leaveLive(forget = false) {
    this.atLive = false;
    if (forget) this.forgetEdge();
  }

  /** Back to the live edge after a pause or a rewind. */
  goLive() {
    if (this.stopped) return;
    this.onUser?.();
    if (this.current?.live && this.behind > 0) {
      void invoke('mpv_command', { args: ['seek', String(this.edge()), 'absolute'] });
    }
    this.atLive = true;
    this.lag = 0;
    if (this.paused) this.togglePause();
  }

  /** Records the stream as it comes, to `Videos\\Nightglass`. */
  async toggleRecording() {
    if (this.recording) return this.stopRecording();
    if (!this.current || this.stopped) return;
    const d = new Date();
    const two = (n: number) => String(n).padStart(2, '0');
    const stamp = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}h${two(d.getMinutes())}`;
    try {
      const path = await invoke<string>('record_path', { name: `${this.current.title} ${stamp}` });
      await invoke('mpv_set', { name: 'stream-record', value: path });
      this.recording = path;
      this.notify(t('Recording'));
    } catch (e) {
      this.notify(t('Recording failed: {error}', { error: String(e) }));
    }
  }

  private async stopRecording() {
    const path = this.recording;
    if (!path) return;
    this.recording = null;
    await invoke('mpv_set', { name: 'stream-record', value: '' }).catch(() => {});
    this.notify(t('Saved to {path}', { path }), 4000);
  }

  /** The video in a small window above the others (PiP), the app free behind it; again to bring it back. */
  async togglePip() {
    // Closing it comes back as `pip-closed`.
    if (this.pip) return void (await invoke('pip_close'));
    if (!this.current || this.stopped) return;
    await this.leaveFullscreen();
    this.pip = true;
    try {
      await invoke('pip_open');
    } catch (e) {
      this.pip = false;
      this.notify(String(e));
    }
  }

  /** Live TV: where following live plays, in the timeline of `time`. */
  get liveEdge(): number {
    return this.time + this.lag;
  }

  /** Films: anywhere. Live TV: within the cache; near the live edge is back to live. */
  seekTo(seconds: number) {
    this.resumeDelay = 0;
    if (this.stopped) return;
    this.dropJump();
    seconds = Math.max(0, seconds);
    this.onUser?.();
    if (this.current?.live) {
      if (seconds >= this.liveEdge - 3) return this.goLive();
      seconds = Math.max(seconds, this.cacheStart);
      this.atLive = false;
    }
    void invoke('mpv_command', { args: ['seek', String(seconds), 'absolute'] });
  }

  /** Live HLS: to the picture shown at `ms` on the broadcaster's clock (see `absoluteTime`). */
  seekAbsolute(ms: number): Promise<void> {
    this.atLive = false;
    return invoke('mpv_seek_absolute', { ms: Math.round(ms) });
  }

  /** 1 is normal speed. */
  setSpeed(speed: number): Promise<void> {
    return invoke('mpv_speed', { speed });
  }

  selectTrack(type: 'audio' | 'sub', id: number | 'no') {
    if (type === 'sub') {
      if (typeof id === 'number' && id < 0) {
        void onlineSubs.select(id, () => {
          this.subtitleChosen = true;
          void invoke('mpv_set', { name: 'sid', value: 'no' });
          this.rememberPair(type, id);
          library.setSubtitles(subtitleChoice(this.tracks, id, library.subtitles));
          void this.applyLanguages();
        }, () => this.notify(t('Could not load online subtitles')));
        return;
      }
      onlineSubs.clear();
    }
    if (id !== 'no' && !this.tracks.some((tr) => tr.type === type && tr.id === id)) return;
    this.rememberPair(type, id);
    void invoke('mpv_set', { name: type === 'audio' ? 'aid' : 'sid', value: String(id) });
    if (type === 'audio') {
      const lang = this.tracks.find((t) => t.type === 'audio' && t.id === id)?.lang;
      if (lang) library.setAudioLang(lang);
    } else {
      this.subtitleChosen = true;
      library.setSubtitles(subtitleChoice(this.tracks, id, library.subtitles));
    }
    void this.applyLanguages();
  }

  private rememberPair(type: 'audio' | 'sub', id: number | 'no') {
    this.pair = undefined;
    const title = titleOf(this.current);
    if (title) library.setTrackPair(title, pickedPair(this.tracks, type, id));
  }

  private applyPair() {
    const ids = this.pair && pairIds(this.nativeTracks, this.pair);
    if (!ids) return;
    this.pair = undefined;
    if (ids.sid) this.subtitleChosen = true;
    if (ids.aid) void invoke('mpv_set', { name: 'aid', value: String(ids.aid) }).catch(() => {});
    if (ids.sid) void invoke('mpv_set', { name: 'sid', value: String(ids.sid) }).catch(() => {});
  }

  selectQuality(id: number | 'auto') {
    const track = this.tracks.find((t) => t.type === 'video' && t.id === id);
    if (id !== 'auto' && !track) return;
    this.quality = id;
    library.setVideoHeight(track?.['demux-h'] ?? null);
    this.setVideo(id);
  }

  private setVideo(id: number | 'auto') {
    const generation = this.generation;
    void invoke('mpv_set', { name: 'vid', value: String(id) }).catch(() => {
      if (this.generation === generation && this.quality === id) {
        this.quality = 'auto';
        library.setVideoHeight(null);
        this.notify(t('Could not change quality'));
      }
    });
  }

  private applyQuality(previous?: VideoVariant) {
    const video: VideoVariant[] = videoQualities(this.tracks);
    const matches = previous && video.filter((tr) =>
      tr['demux-h'] === previous['demux-h'] && tr['hls-bitrate'] === previous['hls-bitrate'] &&
      tr['demux-fps'] === previous['demux-fps'] && tr.codec === previous.codec && tr.title === previous.title
    );
    if (matches?.some((tr) => tr.id === this.quality && tr.group === previous?.group)) return;
    this.quality = 'auto';
    if (video.length < 2) return;
    const track = matches?.[0] ?? (library.videoHeight && video.find((tr) => tr['demux-h'] === library.videoHeight));
    if (track) {
      this.quality = track.id;
      this.setVideo(track.id);
    }
  }

  private applyCaptions() {
    const sid = this.subtitleChosen ? null : captionCorrection(this.tracks, library.subtitles);
    if (sid !== null) void invoke('mpv_set', { name: 'sid', value: String(sid) });
  }

  private async applyLanguages() {
    const list = (lang: string | null) => (lang ? lang : '');
    await invoke('mpv_set', { name: 'alang', value: list(library.audioLang) }).catch(() => {});
    await invoke('mpv_set', { name: 'slang', value: list(library.subLang) }).catch(() => {});
  }

  setVolume(volume: number) {
    library.setVolume(volume, false);
    void this.applyVolume();
    this.notify(t('Volume {n}%', { n: library.volume }));
  }

  toggleMute() {
    library.setVolume(library.volume, !library.muted);
    void this.applyVolume();
    this.notify(library.muted ? t('Muted') : t('Volume {n}%', { n: library.volume }));
  }

  private async applyVolume() {
    await invoke('mpv_set', { name: 'volume', value: String(library.outputVolume) }).catch(() => {});
    await invoke('mpv_set', { name: 'mute', value: library.muted ? 'yes' : 'no' }).catch(() => {});
  }

  private attempt: string | null = null;

  trying(text: string) {
    this.attempt = text;
    this.notify(text);
  }

  /** Something new is asked for: an error with nothing playing was about the request before it. */
  asking() {
    this.settle();
    this.denied = null;
    dial.cancel();
    if (this.refusal && this.osd === this.refusal) this.osd = null;
    if (this.current) return;
    this.error = null;
    this.unopened = null;
  }

  /** The attempt `trying` told about is over: its message goes, another one stays. */
  settle() {
    if (this.attempt && this.osd === this.attempt) this.osd = null;
    this.attempt = null;
  }

  /** A short message at the bottom of the window. */
  notify(text: string, ms = 1600) {
    this.osd = text;
    clearTimeout(this.osdTimer);
    this.osdTimer = setTimeout(() => (this.osd = null), ms);
  }

  private handle(e: MpvEvent) {
    switch (e.event) {
      case 'playback-restart':
        this.loading = false;
        if (!this.started && this.current) {
          if (this.current.item && this.current.live) library.tuned(this.current.item.id);
          if (this.current.onprogress) library.resumed(this.current.id);
          this.current.transferred = false;
        }
        this.started = true;
        this.trackEdge();
        this.applyMove();
        clearTimeout(this.stallTimer);
        this.reconnecting = 0;
        this.watchSteady();
        break;
      case 'end-file': {
        const p = this.current;
        if (!p || (e.reason !== 'eof' && e.reason !== 'error')) break;
        if (this.waitFree(p, e.error)) break;
        // A live stream never ends on its own: the server dropped it.
        if (p.live) this.dropped(p, e.error, this.started || this.reconnecting > 0);
        else if (e.reason === 'error') {
          this.fail(e.error);
        } else {
          // Watched to the end: tell it so, then the next episode if there is one.
          if (p.onprogress && this.duration > 0) p.onprogress(this.duration, this.duration, true);
          this.started = false;
          // Something else asked for meanwhile takes the place, not the next episode.
          const asked = this.pending();
          if (!asked && !p.next) return this.stop();
          this.ended = true;
          this.loading = true;
          if (!asked) p.next?.play();
        }
        break;
      }
      case 'property':
        if (e.name === 'time-pos') this.absoluteTime = e.absolute ?? null;
        this.property(e.name, e.value);
        break;
    }
  }

  private property(name: string, value: unknown) {
    const n = typeof value === 'number' ? value : 0;
    switch (name) {
      case 'pause':
        this.paused = value === true;
        if (this.paused && this.current?.live) this.atLive = false;
        break;
      case 'paused-for-cache':
        this.buffering = value === true;
        clearTimeout(this.stallTimer);
        if (this.buffering && this.current?.live) this.watchStall(this.current);
        this.watchSteady();
        break;
      case 'time-pos':
        if (typeof value !== 'number' || this.jump) break;
        if (this.atLive && n < this.time - 60) this.forgetEdge();
        this.time = n;
        this.report(false);
        this.trackEdge();
        break;
      case 'seekable':
        this.seekable = value === true;
        break;
      case 'duration':
        this.duration = n;
        break;
      case 'cache-start':
        this.cacheStart = n;
        break;
      case 'demuxer-cache-time':
        if (n < this.cacheTime - 60) this.forgetEdge();
        this.cacheTime = n;
        this.trackEdge();
        break;
      case 'width':
        this.width = n;
        break;
      case 'height':
        this.height = n;
        break;
      case 'track-list': {
        const previous = this.nativeTracks.find((tr) => tr.type === 'video' && tr.id === this.quality);
        this.nativeTracks = Array.isArray(value) ? (value as Track[]) : [];
        this.applyQuality(previous);
        this.applyPair();
        this.applyCaptions();
        break;
      }
    }
    if (this.started && (this.resumeDelay || name === 'track-list')) this.applyMove();
  }
}

export const player = new Player();
