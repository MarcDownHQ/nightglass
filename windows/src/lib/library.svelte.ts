import { MOBILE } from './platform';
import { SvelteSet } from 'svelte/reactivity';
import type { SortMode } from './lineup';
import type { Episode, LiveItem } from './models';
import { mpvVolume, volumePercent } from './volume';
import { dateLocale, t } from './i18n.svelte';
import { encodePin, pinAttempts, verifyPin } from './pin';
import { prefs } from './prefs';
import type { SubtitlePrefs } from './subtitles';
import type { TrackPair } from './tracks';

/** An episode as it is remembered: what the Continue row shows. Its address can hold an account's password, and changes with it. */
export type SavedEpisode = Pick<Episode, 'id' | 'title' | 'season' | 'number' | 'aired' | 'duration' | 'availableUntil' | 'protected'>;
/** What a Continue card needs to play again, without the screen that started it. */
export type Resume = { kind: 'movie'; id: string } | { kind: 'episode'; series: string; episode: SavedEpisode };

function savedResume(resume: Resume): Resume {
  if (resume.kind !== 'episode') return resume;
  const { id, title, season, number, aired, duration, availableUntil, protected: encrypted } = resume.episode;
  return { ...resume, episode: { id, title, season, number, aired, duration, availableUntil, protected: encrypted } };
}

export interface Progress {
  position: number;
  duration: number;
  /** Unix ms of the last save: the Continue row is most recent first. */
  updated: number;
  watched: boolean;
  resume: Resume;
  dismissed?: boolean;
}

/** An imported backup can hold anything. */
const complete = (p?: Partial<Progress> | null) => !!p && (p.resume?.kind === 'movie' || (p.resume?.kind === 'episode' && !!p.resume.episode));

/** Earlier versions, and their backups, kept the addresses of episodes: they are dropped from storage too. */
function savedProgress(): Record<string, Progress> {
  const read = prefs.json<Record<string, Progress> | null>('progress', {}) ?? {};
  const progress = Object.fromEntries(Object.entries(read).filter(([, p]) => complete(p)).map(([id, p]) => [id, { ...p, resume: savedResume(p.resume) }]));
  if (JSON.stringify(progress) !== JSON.stringify(read)) prefs.setJson('progress', progress);
  return progress;
}

/** Past this share of the duration a film counts as watched: the credits don't need to run. */
export const WATCHED = 0.92;
const KEEP = 300;
const RECENTS = 10;

/** A favourites list: its own tab, its own order, its own numbers. */
export interface FavoriteList {
  id: string;
  name: string;
  /** Channel ids, in the order the user set. */
  items: string[];
}

/** A programme to be told about when it starts. */
/** How long before a program its reminder comes, in seconds. */
export const REMIND_BEFORE = 60;

export interface Reminder {
  /** The channel's item id. */
  channel: string;
  channelName: string;
  title: string;
  start: number;
  end: number;
}

const same = (channel: string, start: number) => (r: Reminder) => r.channel === channel && r.start === start;

/** The first list holds what was starred before lists existed. */
function initialLists(): FavoriteList[] {
  const saved = prefs.json<FavoriteList[] | null>('favoriteLists', null);
  return saved ?? [{ id: 'favorites', name: 'Favorites', items: prefs.json<string[]>('favorites', []) }];
}

type Feeds = Pick<LiveItem, 'id' | 'variants'>;

/** What the user did with the catalogs: recents, hidden channels and categories, where they stopped, volume and languages. */
class Library {
  /** Ids of the last channels tuned, most recent first. */
  recents = $state<string[]>(prefs.json('recents', []));
  hiddenChannels = new SvelteSet<string>(prefs.json('hiddenChannels', []));
  /** Category keys (`categoryKey`), hidden in every source. */
  hiddenGroups = new SvelteSet<string>(prefs.json('hiddenGroups', []));
  /** Category keys pinned at the top of the Live sidebar. */
  pinnedGroups = new SvelteSet<string>(prefs.json('pinnedGroups', []));
  /** Films and series kept for later (Ma liste). */
  myList = new SvelteSet<string>(prefs.json('myList', []));
  favoriteLists = $state<FavoriteList[]>(initialLists());
  /** Category keys in the order the user set; the others follow in playlist order. */
  categoryOrder = $state<string[]>(prefs.json('categoryOrder', []));
  /** Category key → name the user gave it. */
  categoryNames = $state<Record<string, string>>(prefs.json('categoryNames', {}));
  sort = $state<SortMode>(prefs.json('sort', 'playlist'));
  /** One row per channel, its HD/SD/backup feeds behind it. */
  mergeDuplicates = $state<boolean>(prefs.json('mergeDuplicates', true));
  /** Channel key → id of the feed the user picked: it leads its row from then on. */
  feeds = $state<Record<string, string>>(prefs.json('feeds', {}));
  /** Only the channels of this country or language prefix. */
  country = $state<string | null>(prefs.json('country', null));
  /** Seconds of live TV watched per channel, for the “Most watched” order. */
  watchTime = $state<Record<string, number>>(prefs.json('watchTime', {}));
  reminders = $state<Reminder[]>(prefs.json('reminders', []));
  /** Channel item id → XMLTV channel id chosen by hand, for channels the guide doesn't match. */
  epgOverrides = $state<Record<string, string>>(prefs.json('epgOverrides', {}));
  pinHash = $state<string | null>(prefs.json('pinHash', null));
  /** Category keys behind the PIN, live and on demand alike. */
  lockedGroups = new SvelteSet<string>(prefs.json('lockedGroups', []));
  /** The PIN was typed in this session: locked categories show until the app closes or is locked again. */
  unlocked = $state(false);
  progress = $state<Record<string, Progress>>(savedProgress());
  // Keep the native level on disk so an upgrade does not make a quiet player louder.
  outputVolume = $state<number>(prefs.json('volume', 100));
  volume = $derived(MOBILE ? this.outputVolume : volumePercent(this.outputVolume));
  muted = $state<boolean>(prefs.json('muted', false));
  /** Language codes of the tracks last picked; mpv selects them by itself on the next file. */
  audioLang = $state<string | null>(prefs.json('audioLang', null));
  subLang = $state<string | null>(prefs.json('subLang', null));
  subOff = $state<boolean>(prefs.json('subOff', false));
  captions = $state<boolean>(prefs.json('captions', false));
  /** Film or series id → the audio and subtitles picked for it, latest last: they win over the languages above. */
  private trackPairs: Record<string, TrackPair> = prefs.json<Record<string, TrackPair> | null>('trackPairs', {}) ?? {};
  /** Height of the video track last picked, chosen again on the next file that has one. */
  videoHeight = $state<number | null>(prefs.json('videoHeight', null));

  private lastSaved = 0;

  /** Saves one of the settings above under its own name. */
  persist(
    key: 'categoryOrder' | 'categoryNames' | 'sort' | 'mergeDuplicates' | 'feeds' | 'country' | 'favoriteLists' | 'watchTime' | 'reminders' | 'epgOverrides' | 'pinHash',
  ) {
    prefs.setJson(key, this[key]);
  }

  /** Whether a category is out of sight behind the PIN right now. */
  isLocked(key: string | null | undefined): boolean {
    return !!key && !this.unlocked && !!this.pinHash && this.lockedGroups.has(key);
  }

  toggleLock(key: string) {
    if (!this.lockedGroups.delete(key)) this.lockedGroups.add(key);
    prefs.setJson('lockedGroups', [...this.lockedGroups]);
  }

  private checkingPin = false;
  private pinRevision = 0;
  private attempts = pinAttempts(prefs.json('pinAttempts', null));

  get pinDelay() {
    return Math.max(0, Math.ceil((this.attempts.retryAt - Date.now()) / 1000));
  }

  private savePin(hash: string | null) {
    this.pinHash = hash;
    this.persist('pinHash');
    this.attempts = { failures: 0, retryAt: 0 };
    prefs.set('pinAttempts', null);
  }

  async setPin(pin: string | null) {
    const revision = ++this.pinRevision;
    const hash = pin ? await encodePin(pin) : null;
    if (this.pinRevision !== revision) return false;
    this.savePin(hash);
    return true;
  }

  async checkPin(pin: string): Promise<boolean> {
    const revision = this.pinRevision;
    const saved = this.pinHash;
    if (!saved || this.checkingPin || this.pinDelay) return false;
    this.checkingPin = true;
    try {
      const verified = await verifyPin(pin, saved);
      if (this.pinRevision !== revision || this.pinHash !== saved) return false;
      if (verified) {
        this.savePin(verified);
        return true;
      }
      const failures = this.attempts.failures + 1;
      const delay = failures < 5 ? 0 : Math.min(300, 30 * 2 ** (failures - 5));
      this.attempts = { failures, retryAt: Date.now() + delay * 1000 };
      prefs.setJson('pinAttempts', this.attempts);
      return false;
    } finally {
      this.checkingPin = false;
    }
  }

  /** The reminders whose program is starting, until they are answered. */
  due = $state.raw<Reminder[]>([]);

  hasReminder(channel: string, start: number): boolean {
    return [...this.reminders, ...this.due].some(same(channel, start));
  }

  toggleReminder(r: Reminder) {
    const matches = same(r.channel, r.start);
    if (this.hasReminder(r.channel, r.start)) {
      this.reminders = this.reminders.filter((x) => !matches(x));
      this.due = this.due.filter((x) => !matches(x));
    } else this.reminders = [...this.reminders, r].sort((a, b) => a.start - b.start);
    this.persist('reminders');
  }

  /** Moves the reminders that start now to `due`, and returns them. Old ones are dropped. */
  takeDue(now: number): Reminder[] {
    const due = this.reminders.filter((r) => r.start - REMIND_BEFORE <= now && r.end > now);
    const keep = this.reminders.filter((r) => r.start - REMIND_BEFORE > now);
    if (keep.length !== this.reminders.length) {
      this.reminders = keep;
      this.persist('reminders');
    }
    this.due = [...this.due.filter((r) => r.end > now), ...due];
    return due;
  }

  setEpgOverride(channel: string, epgId: string | null) {
    if (epgId) this.epgOverrides[channel] = epgId;
    else delete this.epgOverrides[channel];
    this.persist('epgOverrides');
  }

  isFavorite(id: string): boolean {
    return this.favoriteLists.some((l) => l.items.includes(id));
  }

  isFavoriteRow(row: Feeds): boolean {
    return this.isFavorite(row.id) || !!row.variants?.some((v) => this.isFavorite(v.id));
  }

  savedFeeds(listId: string, row: Feeds): string[] {
    const ids = new Set([row.id, ...(row.variants ?? []).map((v) => v.id)]);
    return this.favoriteLists.find((l) => l.id === listId)?.items.filter((id) => ids.has(id)) ?? [];
  }

  toggleRow(listId: string, row: Feeds, id = row.id) {
    const saved = this.savedFeeds(listId, row);
    if (!saved.length) this.toggleFavorite(listId, id);
    else for (const feed of saved) this.toggleFavorite(listId, feed);
  }

  /** Adds to the list or takes out of it. */
  toggleFavorite(listId: string, id: string) {
    const list = this.favoriteLists.find((l) => l.id === listId);
    if (!list) return;
    list.items = list.items.includes(id) ? list.items.filter((i) => i !== id) : [...list.items, id];
    this.persist('favoriteLists');
  }

  /** Moves a channel in its list: by `delta` places, or before `before` (drag and drop). */
  moveFavorite(listId: string, id: string, delta: number | { before: string | null }) {
    const list = this.favoriteLists.find((l) => l.id === listId);
    if (!list) return;
    const rest = list.items.filter((i) => i !== id);
    let at: number;
    if (typeof delta === 'number') at = Math.max(0, Math.min(rest.length, list.items.indexOf(id) + delta));
    else at = delta.before === null ? rest.length : Math.max(0, rest.indexOf(delta.before));
    rest.splice(at, 0, id);
    list.items = rest;
    this.persist('favoriteLists');
  }

  createList(name: string): FavoriteList {
    const list = { id: crypto.randomUUID(), name, items: [] };
    this.favoriteLists.push(list);
    this.persist('favoriteLists');
    return this.favoriteLists[this.favoriteLists.length - 1];
  }

  renameList(listId: string, name: string) {
    const list = this.favoriteLists.find((l) => l.id === listId);
    if (list && name.trim()) list.name = name.trim();
    this.persist('favoriteLists');
  }

  deleteList(listId: string) {
    this.favoriteLists = this.favoriteLists.filter((l) => l.id !== listId);
    this.persist('favoriteLists');
  }

  /** Live TV watched: counted once the channel has played a minute. */
  watched(id: string, seconds: number) {
    if (seconds < 60) return;
    this.watchTime[id] = (this.watchTime[id] ?? 0) + Math.round(seconds);
    this.persist('watchTime');
  }

  tuned(id: string) {
    this.recents = [id, ...this.recents.filter((r) => r !== id)].slice(0, RECENTS);
    prefs.setJson('recents', this.recents);
  }

  toggleHidden(set: SvelteSet<string>, value: string) {
    if (!set.delete(value)) set.add(value);
    const key = set === this.hiddenGroups ? 'hiddenGroups' : set === this.pinnedGroups ? 'pinnedGroups' : set === this.myList ? 'myList' : 'hiddenChannels';
    prefs.setJson(key, [...set]);
  }

  /** Saved every few seconds of playback, and at the end. */
  record(id: string, resume: Resume, position: number, duration: number, force = false) {
    if (!(duration > 0)) return;
    const watched = position / duration >= WATCHED;
    const previous = this.progress[id];
    // State and storage change every few seconds, not on every frame: the screens under the player derive from it.
    if (!force && !(watched && !previous?.watched) && Math.abs(position - this.lastSaved) < 5) return;
    this.lastSaved = position;
    this.progress[id] = { position: watched ? 0 : position, duration, updated: Date.now(), watched: watched || (previous?.watched ?? false), dismissed: previous?.dismissed, resume: savedResume(resume) };
    this.save();
  }

  markEpisodes(series: string, episodes: Episode[]) {
    for (const episode of episodes) this.mark(episodeKey(series, episode), { kind: 'episode', series, episode }, true);
    this.save();
  }

  setWatched(id: string, resume: Resume, watched: boolean) {
    this.mark(id, resume, watched);
    this.save();
  }

  private mark(id: string, resume: Resume, watched: boolean) {
    const p = this.progress[id];
    this.progress[id] = { position: 0, duration: p?.duration ?? 0, updated: Date.now(), watched, resume: savedResume(resume) };
  }

  /** Where to start: the saved position, unless it was watched to the end or barely started. */
  startAt(id: string): number {
    const p = this.progress[id];
    return p && !p.watched && p.position > 30 ? p.position : 0;
  }

  resumed(id: string) {
    if (this.progress[id]?.dismissed) {
      delete this.progress[id].dismissed;
      this.save();
    }
  }

  dismiss(id: string) {
    const p = this.progress[id];
    if (!p) return;
    p.dismissed = true;
    this.save();
  }

  /** The films and series of a source kept in My list or started, by their ID in the source. */
  titlesOf(source: string): string[] {
    const ids = [...this.myList, ...Object.values(this.progress).map(({ resume }) => (resume.kind === 'movie' ? resume.id : resume.series))];
    return ids.flatMap((id) => (id.startsWith(source) ? [id.slice(source.length)] : []));
  }

  /** Unfinished films and episodes, most recent first; one episode per series. */
  get continuing(): [string, Progress][] {
    const seen = new Set<string>();
    return Object.entries(this.progress)
      .filter(([, p]) => !p.watched && p.position > 30)
      .sort(([, a], [, b]) => b.updated - a.updated)
      .filter(([, p]) => {
        if (p.resume.kind !== 'episode') return true;
        if (seen.has(p.resume.series)) return false;
        seen.add(p.resume.series);
        return true;
      })
      .filter(([,p])=>!p.dismissed);
  }

  private save() {
    // Oldest entries go first once the list is long.
    const entries = Object.entries(this.progress);
    if (entries.length > KEEP) {
      entries.sort(([, a], [, b]) => b.updated - a.updated);
      this.progress = Object.fromEntries(entries.slice(0, KEEP));
    }
    prefs.setJson('progress', this.progress);
  }

  setVolume(volume: number, muted = this.muted) {
    const percent = Math.round(Math.min(130, Math.max(0, volume)));
    if (percent !== this.volume) this.outputVolume = MOBILE ? percent : mpvVolume(percent);
    this.muted = muted;
    prefs.setJson('volume', this.outputVolume);
    prefs.setJson('muted', this.muted);
  }

  setAudioLang(lang: string | null) {
    this.audioLang = lang;
    prefs.setJson('audioLang', lang);
  }

  trackPair(title: string): TrackPair | undefined {
    return this.trackPairs[title];
  }

  /** Without a pair, the title follows the languages last picked again. */
  setTrackPair(title: string, pair: TrackPair | undefined) {
    const others = Object.entries(this.trackPairs).filter(([id]) => id !== title);
    this.trackPairs = Object.fromEntries((pair ? [...others, [title, pair] as const] : others).slice(-KEEP));
    prefs.setJson('trackPairs', this.trackPairs);
  }

  setVideoHeight(height: number | null) {
    this.videoHeight = height;
    prefs.setJson('videoHeight', height);
  }

  get subtitles(): SubtitlePrefs {
    return { lang: this.subLang, off: this.subOff, captions: this.captions };
  }

  setSubtitles({ lang, off, captions }: SubtitlePrefs) {
    this.subLang = lang;
    this.subOff = off;
    this.captions = captions;
    prefs.setJson('subLang', lang);
    prefs.setJson('subOff', off);
    prefs.setJson('captions', captions);
  }
}

export const library = new Library();

/** A list's name as shown: the first list keeps its default name in the user's language until renamed. */
export function listLabel(list: FavoriteList): string {
  return list.id === 'favorites' && list.name === 'Favorites' ? t('Favorites') : list.name;
}

export function episodeKey(series: string, episode: SavedEpisode): string {
  return `${series}/${episode.id}`;
}

/** "S2E5", "E5", or for a dated broadcast the day it aired. */
export function episodeLabel(e: SavedEpisode): string {
  if (e.number != null) return e.season != null ? `S${e.season}E${e.number}` : `E${e.number}`;
  return e.aired ? new Date(e.aired * 1000).toLocaleDateString(dateLocale(), { day: 'numeric', month: 'short', year: 'numeric' }) : '';
}

/** The episode's label and title, either left out when missing. */
export function episodeLine(e: SavedEpisode): string {
  return [episodeLabel(e), e.title].filter(Boolean).join(' · ');
}
