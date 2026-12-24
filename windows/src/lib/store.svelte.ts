import { plural, t } from './i18n.svelte';
import { Channel as IpcChannel, invoke } from '@tauri-apps/api/core';
import { SvelteSet } from 'svelte/reactivity';
import { episodeKey, episodeLabel, episodeLine, library } from './library.svelte';
import { categoryKey, categoryLabel, channelKey, fold, groupDuplicates, splitCountry } from './lineup';
import {
  epgKey,
  sourceCacheKey,
  type Catalog,
  type CatalogProgress,
  type Channel,
  type Episode,
  type Info,
  type LiveItem,
  type MovieItem,
  type Playback,
  type Programme,
  type Prompt,
  type ProviderInfo,
  type SeriesItem,
  type Source,
} from './models';
import { options } from './options.svelte';
import { dial } from './nav.svelte';
import { player, type Playable } from './player.svelte';
import { withoutOverlaps } from './epg';
import { errorText, promptOf, protectedOff } from './errors';
import { playPrompt } from './playPrompt.svelte';
import { ANDROID, IOS } from './platform';
import { prefs } from './prefs';
import { hiddenField, sameOrigin, sourceField } from './sourceField';
import { locked, widevine } from './widevine.svelte';

interface TuneOptions {
  transferred?: boolean;
  fullscreen?: boolean;
  wanted?: () => boolean;
}

function noSetup(p: ProviderInfo) {
  return p.fields.every((f) => !f.required && f.kind !== 'secret' && f.default?.trim()) &&
    (p.presets.length === 0 || (p.presets.length === 1 && !Object.keys(p.presets[0].config).length));
}

class Store {
  providers = $state.raw<ProviderInfo[]>([]);
  sources = $state.raw<Source[]>([]);
  loadingSources = $state(true);
  catalogs = $state.raw<Record<string, Catalog>>({});
  loading = new SvelteSet<string>();
  progress = $state<Record<string, Omit<CatalogProgress, 'live'>>>({});
  availableProviders = $derived(this.providers.filter((p) => p.fields.length > 0 || !noSetup(p) || !this.sources.some((s) => s.provider === p.id)));
  errors = $state<Record<string, string>>({});
  /** Sources whose plugin waits for the user (a sign-in on another device), by id. */
  prompts = $state<Record<string, Prompt>>({});
  /** Why the saved sources could not be read (keyring locked…): until the next launch, saving would replace them. */
  sourcesError = $state<string | null>(null);
  /** Programmes per normalised EPG id, sorted by start. */
  guide = $state.raw<Record<string, Programme[]>>({});
  /** Source the screens show; null means every source. */
  activeSource = $state<string | null>(prefs.get('activeSource'));
  /** Android TV: the small catalog (known platforms; US, FR and ES only). On unless turned off in Sources. */
  reduced = $state(prefs.get('reducedCatalog') !== '0');

  /** What the backend is told: nothing off Android, where it keeps the whole catalog. */
  get reducedArg(): boolean | undefined {
    return ANDROID ? this.reduced : undefined;
  }

  setReduced(on: boolean) {
    this.reduced = on;
    prefs.set('reducedCatalog', on ? null : '0');
    for (const s of this.sources) void this.refresh(s);
  }
  /** Unix seconds, ticking every 30 s for progress lines and now/next. */
  now = $state(Date.now() / 1000);

  visibleSources = $derived(
    this.sources.some((s) => s.id === this.activeSource) ? this.sources.filter((s) => s.id === this.activeSource) : this.sources,
  );
  sourceLabel = $derived(this.visibleSources.length === 1 ? this.visibleSources[0].name : t('All sources'));

  /**
   * Every channel of the sources shown, hidden ones included. Playlists without tvg-chno get their
   * position in their own source as number, so every channel can be dialled and keeps its number
   * whichever sources are shown.
   */
  allChannels = $derived(this.channelRows(this.visibleSources));

  private channelRows(sources: Source[]) {
    return sources.flatMap((source) =>
      (this.catalogs[source.id]?.channels ?? []).map(
        (channel, i): LiveItem => {
          const id = source.id + channel.id;
          const epgId = library.epgOverrides[id];
          const numbered = channel.number === null ? { ...channel, number: i + 1 } : channel;
          return { id, source, channel: epgId ? { ...numbered, epgId } : numbered };
        },
      ),
    );
  }

  /** The channels the screens list, zap and search: without the hidden channels and categories. */
  channels = $derived(this.allowedChannels(this.allChannels));

  channelsFrom(sources: Source[]) {
    return this.allowedChannels(this.channelRows(sources));
  }

  private allowedChannels(rows: LiveItem[]) {
    return !library.hiddenChannels.size && !library.hiddenGroups.size && !this.locking
      ? rows
      : rows.filter((c) => {
          if (library.hiddenChannels.has(c.id)) return false;
          const key = c.channel.group && categoryKey(c.channel.group);
          return !(key && (library.hiddenGroups.has(key) || library.isLocked(key)));
        });
  }

  /** Country or language prefixes found in the channels, most channels first. */
  countries = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const c of this.channels) {
      const code = countryOf(c);
      if (code) counts.set(code, (counts.get(code) ?? 0) + 1);
    }
    return [...counts].sort((a, b) => b[1] - a[1]).map(([code]) => code);
  });

  private mergeFeeds(list: LiveItem[]): LiveItem[] {
    const picked = library.feeds;
    return groupDuplicates(list, (c) => c.channel.name).map(({ lead, variants }) => {
      if (variants.length < 2) return lead;
      // The feed the user picked leads, the others stay behind it in quality order as fallbacks.
      const chosen = variants.find((v) => v.id === picked[channelKey(lead.channel.name)]);
      if (chosen) variants = [chosen, ...variants.filter((v) => v !== chosen)];
      return { ...variants[0], variants };
    });
  }

  /**
   * What the Live screen lists: the country picked, duplicates merged behind their best feed, in the
   * order chosen. Zapping and the guide keep to it. Number keys use the original source numbers.
   */
  lineup = $derived.by(() => {
    let list = this.channels;
    const country = library.country;
    if (country && this.countries.includes(country)) list = list.filter((c) => countryOf(c) === country);
    return this.orderedChannels(list);
  });

  /** Keep the chosen order and feed grouping when playing outside the browsing filter. */
  orderedChannels(list: LiveItem[]): LiveItem[] {
    if (library.mergeDuplicates) list = this.mergeFeeds(list);
    switch (library.sort) {
      case 'name':
        return [...list].sort((a, b) => fold(categoryLabel(a.channel.name)).localeCompare(fold(categoryLabel(b.channel.name))));
      case 'number':
        return [...list].sort((a, b) => (a.channel.number ?? Infinity) - (b.channel.number ?? Infinity));
      case 'watched': {
        const time = (c: LiveItem) => (c.variants ?? [c]).reduce((sum, v) => sum + (library.watchTime[v.id] ?? 0), 0);
        return [...list].sort((a, b) => time(b) - time(a));
      }
      default:
        return list;
    }
  }

  /** Categories as the tabs show them: one per name across sources and prefixes, in the order set. */
  categories = $derived(categoriesOf(this.lineup));

  /** Every category, the hidden ones included: the Organize window. */
  allCategories = $derived(categoriesOf(this.allChannels));

  /** Some categories are behind the PIN and it was not typed. */
  get locking(): boolean {
    return !!library.pinHash && !library.unlocked && library.lockedGroups.size > 0;
  }

  movies = $derived(this.moviesFrom(this.visibleSources));

  moviesFrom(sources: Source[]) {
    return sources.flatMap((source) =>
      (this.catalogs[source.id]?.movies ?? [])
        .filter((m) => !this.locking || !library.isLocked(m.group && categoryKey(m.group)))
        .map((movie): MovieItem => ({ id: source.id + movie.id, source, movie })),
    );
  }

  series = $derived(this.seriesFrom(this.visibleSources));

  seriesFrom(sources: Source[]) {
    return sources.flatMap((source) =>
      (this.catalogs[source.id]?.series ?? [])
        .filter((s) => !this.locking || !library.isLocked(s.group && categoryKey(s.group)))
        .map((series): SeriesItem => ({ id: source.id + series.id, source, series })),
    );
  }

  async init() {
    setInterval(() => (this.now = Date.now() / 1000), 30_000);
    [this.providers, this.sources] = await Promise.all([
      invoke<ProviderInfo[]>('providers'),
      invoke<Source[]>('sources_load').catch((e) => {
        this.sourcesError = String(e);
        return [];
      }),
    ]);
    this.loadingSources = false;
    // Last launch's catalogs and guides first, so the screens fill at once; then the network.
    await Promise.all(this.sources.map((s) => this.restore(s)));
    for (const s of this.sources) void this.refresh(s);
    // While the app stays open (a TV left on), catalogs and guides reload on their own.
    setInterval(() => this.refreshStale(), 10 * 60_000);
  }

  /** Unix ms of each source's last successful load. */
  private refreshed: Record<string, number> = {};

  refreshStale() {
    if (!options.refreshHours) return;
    const due = Date.now() - options.refreshHours * 3_600_000;
    for (const s of this.sources) {
      if (!this.loading.has(s.id) && (this.refreshed[s.id] ?? 0) < due) void this.refresh(s);
    }
  }

  private async restore(source: Source) {
    try {
      const [catalog, guide] = await Promise.all([
        invoke<Catalog | null>('catalog_cached', { id: sourceCacheKey(source) }),
        invoke<Record<string, Programme[]> | null>('guide_cached', { id: sourceCacheKey(source) }),
      ]);
      if (!this.sources.includes(source)) return;
      if (catalog && !this.catalogs[source.id]) {
        this.catalogs = { ...this.catalogs, [source.id]: catalog };
        this.mergeProgrammes(source.id, catalog);
      }
      if (guide) this.mergeGuide(source.id, guide);
    } catch (e) {
      console.warn(`cache ${source.name}: ${e}`);
    }
  }

  private refreshes = new Map<string, symbol>();
  private guides = new Map<string, symbol>();
  private editing = new Set<Source>();

  connect(source: Source, active: () => boolean = () => true): Promise<Catalog | undefined> {
    return new Promise((resolve, reject) => {
      void this.load(source, { active, resolve, reject });
    });
  }

  refresh(source: Source) {
    if (this.editing.has(source)) return Promise.resolve();
    return this.load(source);
  }

  private async load(source: Source, pending?: {
    active: () => boolean;
    resolve: (catalog?: Catalog) => void;
    reject: (error: unknown) => void;
  }) {
    const id = source.id;
    const request = Symbol();
    this.refreshes.set(id, request);
    const current = () => this.refreshes.get(id) === request;
    this.loading.add(id);
    delete this.progress[id];
    delete this.errors[id];
    const accept = (catalog: Catalog) => {
      if (!current() || (pending && !pending.active())) return false;
      delete this.prompts[id];
      if (pending) {
        this.add(source, catalog);
        pending.resolve(catalog);
        pending = undefined;
      } else {
        this.setCatalog(source, catalog);
      }
      return true;
    };
    try {
      const progress = new IpcChannel<CatalogProgress>();
      progress.onmessage = ({ live, ...status }) => {
        if (!current() || (pending && !pending.active())) return;
        if (live) {
          const previous = this.catalogs[id];
          if (!accept(previous ? { ...live, movies: previous.movies, series: previous.series } : live)) return;
        }
        this.progress[id] = status;
      };
      const catalog = await invoke<Catalog>('catalog', { source, reduced: this.reducedArg, progress });
      if (!current()) return;
      if (this.progress[id] && !pending) {
        this.catalogs = { ...this.catalogs, [id]: catalog };
      } else if (!accept(catalog)) return;
      this.refreshed[id] = Date.now();
    } catch (e) {
      if (!current()) return;
      if (pending) {
        pending.reject(e);
        pending = undefined;
        return;
      }
      const prompt = promptOf(e);
      if (prompt && this.sources.some((s) => s.id === id)) this.prompts[id] = prompt;
      else if (!prompt) {
        delete this.prompts[id];
        this.errors[id] = String(e);
      }
    } finally {
      if (pending && current() && !pending.active() && !this.sources.some((s) => s.id === id)) void invoke('cache_drop', { id: sourceCacheKey(source) });
      pending?.resolve();
      if (current()) {
        this.refreshes.delete(id);
        this.loading.delete(id);
        delete this.progress[id];
      }
    }
  }

  private setCatalog(source: Source, catalog: Catalog) {
    this.guides.delete(source.id);
    this.catalogs = { ...this.catalogs, [source.id]: catalog };
    this.mergeProgrammes(source.id, catalog);
    if (catalog.epgUrl) void this.loadGuide(source, catalog.epgUrl, catalog.channels);
  }

  private mergeProgrammes(id: string, catalog: Catalog) {
    if (!catalog.programmes?.length) return;
    const guide: Record<string, Programme[]> = {};
    for (const p of catalog.programmes) (guide[epgKey(p.channel)] ??= []).push(p);
    this.mergeGuide(id, guide);
  }

  /** Downloads the source's guide again: after a channel was matched by hand. */
  reloadGuide(source: Source) {
    const catalog = this.catalogs[source.id];
    if (catalog?.epgUrl) void this.loadGuide(source, catalog.epgUrl, catalog.channels);
  }

  async loadGuide(source: Source, url: string, channels: Channel[]) {
    if (this.editing.has(source)) return;
    const ids = channels.map((c) => library.epgOverrides[source.id + c.id] ?? c.epgId);
    const keys = [...new Set(ids.flatMap((id) => (id ? [epgKey(id)] : [])))];
    if (!keys.length) return;
    const request = Symbol();
    this.guides.set(source.id, request);
    try {
      const guide = await invoke<Record<string, Programme[]>>('guide', { url, keys, cache: sourceCacheKey(source) });
      if (this.guides.get(source.id) === request) this.mergeGuide(source.id, guide);
    } catch (e) {
      console.warn(`guide ${source.name}: ${e}`);
    }
  }

  private guideBySource = new Map<string, Record<string, Programme[]>>();

  private mergeGuide(id: string, incoming: Record<string, Programme[]>) {
    const own = this.guideBySource.get(id) ?? {};
    const merged = { ...this.guide };
    for (const [key, list] of Object.entries(incoming)) {
      own[key] = withoutOverlaps([...(own[key] ?? []), ...list]);
      merged[key] = withoutOverlaps([...(merged[key] ?? []), ...list]);
    }
    this.guideBySource.set(id, own);
    this.guide = merged;
  }

  private forgetGuide(id: string) {
    const old = this.guideBySource.get(id);
    if (!old) return;
    this.guideBySource.delete(id);
    const merged = { ...this.guide };
    const remaining = [...this.guideBySource.values()];
    for (const key of Object.keys(old)) {
      const entries = remaining.flatMap(guide => guide[key] ?? []);
      if (entries.length) merged[key] = withoutOverlaps(entries);
      else delete merged[key];
    }
    this.guide = merged;
  }

  addedMessage(id: string, catalog: Catalog) {
    if (this.progress[id]) return plural(catalog.channels.length, '{n} channel ready', '{n} channels ready');
    return t('Added · {channels} channels, {movies} movies, {series} series', {
      channels: catalog.channels.length, movies: catalog.movies.length, series: catalog.series.length,
    });
  }

  private add(source: Source, catalog: Catalog) {
    this.sources = [...this.sources, source];
    void this.save();
    this.setCatalog(source, catalog);
  }

  /** A source whose plugin first waits for the user: its catalog comes once the prompt is answered. */
  addWaiting(source: Source, prompt: Prompt) {
    this.sources = [...this.sources, source];
    void this.save();
    this.prompts[source.id] = prompt;
  }

  /** From a settings file: same ids replace, others are added; then everything reloads. */
  async importSources(list: Source[]) {
    const ids = new Set(list.map((s) => s.id));
    if (!list.length) return;
    if (this.sourcesError) throw Error(t('Saved sources could not be read; changes are not saved until the next launch.'));
    const sources = [...this.sources.filter((s) => !ids.has(s.id)), ...list];
    await invoke('sources_save', { sources });
    this.sources = sources;
  }

  async editSource(original: Source, name: string, fields: Record<string, string>) {
    const failed = () => Error(t('Could not save this source.'));
    const provider = this.provider(original);
    if (!provider || !name.trim() || this.sourcesError || !this.sources.includes(original)) throw failed();
    const config = { ...original.config };
    for (const field of provider.fields) {
      if (!Object.hasOwn(fields, field.key) && original.config[field.key] && hiddenField(field, original.config[field.key])) continue;
      const raw = fields[field.key] ?? '';
      if (!raw.trim()) {
        if (field.required) throw failed();
        delete config[field.key];
      } else {
        try {
          config[field.key] = await sourceField(field, raw);
        } catch {
          throw Error(t('Check the source address.'));
        }
      }
    }
    const moved = provider.fields.some(f => (f.kind === 'url' || f.kind === 'location') && !sameOrigin(original.config[f.key], config[f.key]));
    if (moved) {
      const kept = provider.fields.find(f => (f.kind === 'secret' || f.kind === 'mac') && config[f.key] && !Object.hasOwn(fields, f.key));
      if (kept) throw Error(t('Re-enter {field} for the new server.', { field: t(kept.label) }));
    }
    const { id } = original;
    const changed = provider.fields.some(f => original.config[f.key] !== config[f.key]);
    const updated = { ...original, name: name.trim(), config };
    if (changed) updated.cacheRevision = crypto.randomUUID();
    try {
      await this.writeSources(async () => {
        if (!this.sources.includes(original) || this.provider(original) !== provider || this.sourcesError) throw failed();
        this.editing.add(original);
        const replace = (s: Source) => s === original ? updated : s;
        await invoke('sources_save', { sources: this.sources.map(replace) });
        if (!this.sources.includes(original)) return;
        this.sources = this.sources.map(replace);
        this.refreshes.delete(id);
        this.guides.delete(id);
        delete this.prompts[id];
        delete this.progress[id];
        if (changed) {
          this.forgetGuide(id);
          const { [id]: _, ...rest } = this.catalogs;
          this.catalogs = rest;
          void invoke('cache_drop', { id: sourceCacheKey(original) }).catch(() => {});
        }
        void this.refresh(updated);
      });
    } catch {
      throw failed();
    } finally {
      this.editing.delete(original);
    }
  }

  remove(source: Source) {
    this.refreshes.delete(source.id);
    this.guides.delete(source.id);
    this.forgetGuide(source.id);
    this.loading.delete(source.id);
    delete this.progress[source.id];
    delete this.errors[source.id];
    this.sources = this.sources.filter((s) => s.id !== source.id);
    const { [source.id]: _, ...rest } = this.catalogs;
    this.catalogs = rest;
    delete this.prompts[source.id];
    if (this.activeSource === source.id) this.setActive(null);
    if (player.current?.item?.source.id === source.id) player.stop();
    void invoke('cache_drop', { id: sourceCacheKey(source) });
    void this.save();
  }

  private writing?: Promise<void>;

  private writeSources(write: () => Promise<void>) {
    const work = this.writing ? this.writing.then(write, write) : write();
    this.writing = work;
    const done = () => { if (this.writing === work) this.writing = undefined; };
    void work.then(done, done);
    return work;
  }

  private async save() {
    if (this.sourcesError) return;
    try {
      await this.writeSources(() => invoke<void>('sources_save', { sources: this.sources }));
    } catch (e) {
      console.error(`sources_save: ${e}`);
    }
  }

  setActive(id: string | null) {
    dial.cancel();
    this.activeSource = id;
    prefs.set('activeSource', id);
  }


  programmes(channel: Channel): Programme[] {
    return (channel.epgId && this.guide[epgKey(channel.epgId)]) || [];
  }

  nowNext(channel: Channel, at = this.now): { now?: Programme; next?: Programme } {
    const list = this.programmes(channel);
    const i = list.findIndex((p) => p.end > at);
    if (i < 0) return {};
    return list[i].start <= at ? { now: list[i], next: list[i + 1] } : { next: list[i] };
  }

  provider(source: Source): ProviderInfo | undefined {
    return this.providers.find((p) => p.id === source.provider);
  }

  /** After plugins were added, removed or reloaded: the source types again, and the catalogs of the sources of `ids`. */
  async pluginsChanged(ids: Set<string>, installed = new Set<string>()) {
    this.providers = await invoke<ProviderInfo[]>('providers');
    if (!this.sourcesError) {
      const added = this.providers
        .filter((p) => installed.has(p.id) && noSetup(p) && !this.sources.some((s) => s.provider === p.id))
        .map((p) => ({ id: crypto.randomUUID(), name: p.presets[0]?.name || p.name, provider: p.id, config: Object.fromEntries(p.fields.map((f) => [f.key, f.default!])) }));
      if (added.length) {
        this.sources = [...this.sources, ...added];
        void this.save();
      }
    }
    for (const s of this.sources) if (ids.has(s.provider)) void this.refresh(s);
  }

  /** What a player opens: asked at play time for providers whose links are short-lived (Stalker, plugins). `shown` is
   * the picture's height on screen, in pixels, when smaller than the player: a multi-view tile. */
  async playback(source: Source, channel: Channel, shown?: number): Promise<Playback> {
    const share = options.restream || this.together;
    if (IOS || share || this.provider(source)?.resolvesStreams) return { ...(await invoke<Playback>('stream_url', { source, channel, shown: shown ?? null, share })), shared: share };
    return { url: channel.stream, headers: channel.headers, shared: false };
  }

  /** What a player opens for `item`: its own playback when it came with one. */
  async itemPlayback(item: LiveItem, shown?: number): Promise<Playback> {
    return item.playback ?? this.playback(item.source, item.channel, shown);
  }

  async playable(item: LiveItem, shown?: number): Promise<Playable> {
    const { channel } = item;
    const { url, headers, drm, tracks, shared } = await this.itemPlayback(item, shown);
    return {
      id: item.id,
      title: channel.name,
      subtitle: this.nowNext(channel).now?.title ?? channel.group ?? '',
      url,
      headers,
      drm,
      tracks,
      live: true,
      media: { kind: 'live', item },
      number: channel.number ?? undefined,
      item,
      fallback: this.fallback(item),
      shared,
    };
  }

  /** A past programme of a channel whose server keeps them, played like a film. */
  async playReplay(item: LiveItem, p: Programme, position?: number) {
    if (player.moving) return;
    const id = `replay:${item.id}:${p.start}`;
    const again = () => this.playReplay(item, p, position);
    if (locked(item.channel)) return widevine.blocked(p.title, again);
    const token = playPrompt.starting(id);
    try {
      const { url, headers, drm, tracks, chapters } = await invoke<Playback>('catchup_url', { source: item.source, channel: item.channel, start: p.start, end: p.end });
      if (!playPrompt.wanted(token)) return;
      playPrompt.done(id);
      player.play({
        id,
        title: p.title,
        start: position,
        media: { kind: 'replay', item, programme: p },
        subtitle: t('{channel} · replay', { channel: item.channel.name }),
        url,
        headers,
        drm,
        tracks,
        live: false,
        chapters,
      });
      void player.expand();
    } catch (e) {
      if (position !== undefined && playPrompt.wanted(token)) playPrompt.done(id);
      else if (playPrompt.wanted(token)) this.unavailable(e, (error) => t('Replay unavailable: {error}', { error }), id, p.title, again);
    }
  }

  /** Whether `p` can be replayed: the channel keeps past programmes and `p` started within that window. */
  canReplay(item: LiveItem, p: Programme, now = this.now): boolean {
    const seconds = item.channel.catchupWindow;
    return !!seconds && p.start <= now && p.start > now - seconds;
  }

  /** The last movie or episode asked for: an answer to an earlier one comes too late. */
  private vodRequest = 0;

  /** Whether an answer still matters: nothing else was asked for or started playing meanwhile. */
  private stillWanted(request: number, playing: Playable | null): boolean {
    return request === this.vodRequest && player.current === playing;
  }

  /** A movie's or an episode's playback, from its provider (which checks a stored link); null once said why not, or when overtaken. */
  private async vod(ask: () => Promise<Playback>, key: string, title: string, again?: () => Promise<void>): Promise<Playback | null> {
    if (player.moving) return null;
    const request = ++this.vodRequest;
    const playing = player.current;
    const token = playPrompt.starting(key);
    const wanted = () => {
      if (!playPrompt.wanted(token)) return false;
      if (this.stillWanted(request, playing)) return true;
      playPrompt.done(key);
      return false;
    };
    try {
      const playback = await ask();
      if (!wanted()) return null;
      playPrompt.done(key);
      return playback;
    } catch (e) {
      if (!wanted()) return null;
      if (!again) playPrompt.done(key);
      else this.unavailable(e, (error) => t('Playback unavailable: {error}', { error }), key, title, again);
      return null;
    }
  }

  /**
   * Why `key` can't play. A plugin waiting for the user keeps its prompt on screen and tries `again` until it plays;
   * an encrypted stream offers to turn protected content on and play `again`.
   */
  private unavailable(e: unknown, said: (error: string) => string, key: string, title: string, again: () => Promise<void>) {
    const prompt = promptOf(e);
    if (prompt) return playPrompt.show(key, title, prompt, again);
    playPrompt.done(key);
    if (protectedOff(e)) widevine.blocked(title, again);
    else player.notify(said(String(e)));
  }

  /** From where it was left, unless `fromStart`. */
  async playMovie(item: MovieItem, fromStart = false, position?: number) {
    if (player.moving) return;
    const { id, source, movie } = item;
    const again = () => this.playMovie(item, fromStart, position);
    if (locked(movie)) return widevine.blocked(movie.name, again);
    const playback = await this.vod(() => invoke<Playback>('movie_url', { source, movie }), id, movie.name, position === undefined ? again : undefined);
    if (!playback) return;
    const resume = { kind: 'movie' as const, id };
    player.play({
      id,
      title: movie.name,
      subtitle: movie.group ?? '',
      url: playback.url,
      headers: playback.headers,
      drm: playback.drm,
      tracks: playback.tracks,
      live: false,
      media: { kind: 'movie', item },
      start: position ?? (fromStart ? 0 : library.startAt(id)),
      onprogress: (t, d, final) => library.record(id, resume, t, d, final),
      chapters: playback.chapters,
    });
    void player.expand();
  }

  /** `list` is the series' episodes, for the next one; asked for when missing (the Continue row). */
  async playEpisode(item: SeriesItem, e: Episode, list?: Episode[], fromStart = false, position?: number) {
    if (player.moving) return;
    const again = () => this.playEpisode(item, e, list, fromStart, position);
    if (locked(e)) return widevine.blocked(e.title, again);
    const id = episodeKey(item.id, e);
    let episodes = list;
    if (!episodes) {
      const token = playPrompt.starting(id);
      try {
        episodes = await this.episodes(item);
      } catch (err) {
        console.warn(`episodes ${item.series.name}: ${errorText(err)}`);
      }
      if (!playPrompt.wanted(token)) return;
      playPrompt.done(id);
    }
    const resume = { kind: 'episode' as const, series: item.id, episode: e };
    const i = episodes?.findIndex((x) => x.id === e.id) ?? -1;
    const next = i >= 0 ? episodes?.[i + 1] : undefined;
    const { source, series } = item;
    const playback = await this.vod(() => invoke<Playback>('episode_url', { source, series, episode: e }), id, e.title, position === undefined ? again : undefined);
    if (!playback) return;
    player.play({
      id,
      title: e.title,
      subtitle: [item.series.name, episodeLabel(e)].filter(Boolean).join(' · '),
      url: playback.url,
      headers: playback.headers,
      drm: playback.drm,
      tracks: playback.tracks,
      live: false,
      media: { kind: 'episode', item, episode: e },
      start: position ?? (fromStart ? 0 : library.startAt(id)),
      onprogress: (t, d, final) => library.record(id, resume, t, d, final),
      next: next && {
        title: episodeLine(next),
        play: () => void this.playEpisode(item, next, episodes),
      },
      chapters: playback.chapters,
    });
    void player.expand();
  }

  episodes({ source, series }: SeriesItem): Promise<Episode[]> {
    return invoke<Episode[]>('episodes', { source, series });
  }

  private infos = new WeakMap<Source, Map<string, Promise<Info>>>();

  /** What the provider says about a film: asked once, then kept. A failed ask is not kept. */
  movieInfo({ source, movie }: MovieItem): Promise<Info> {
    return this.info(source, `movie:${movie.id}`, () => invoke<Info>('movie_info', { source, movie }));
  }

  seriesInfo({ source, series }: SeriesItem): Promise<Info> {
    return this.info(source, `series:${series.id}`, () => invoke<Info>('series_info', { source, series }));
  }

  private info(source: Source, key: string, ask: () => Promise<Info>): Promise<Info> {
    let cached = this.infos.get(source);
    if (!cached) {
      cached = new Map();
      this.infos.set(source, cached);
    }
    let p = cached.get(key);
    if (!p) {
      p = ask();
      cached.set(key, p);
      p.catch(() => cached.delete(key));
    }
    return p;
  }

  /** Resolve before merging feeds. A number belongs to its source, regardless of what is playing. */
  numberMatches(n: number): LiveItem[] {
    const matches = this.channels.filter((c) => c.channel.number === n);
    if (!library.mergeDuplicates || matches.length < 2) return matches;
    // Keep quality variants only within the same source and number, including for automatic fallback.
    const sources = new Map<string, LiveItem[]>();
    for (const item of matches) {
      const group = sources.get(item.source.id);
      if (group) group.push(item);
      else sources.set(item.source.id, [item]);
    }
    return [...sources.values()].flatMap((items) => this.mergeFeeds(items));
  }

  dialChannel(n: number, tune: (item: LiveItem) => void) {
    const matches = this.numberMatches(n);
    if (!matches.length) player.notify(t('Channel {n} unavailable · {source}', { n, source: this.sourceLabel }));
    else if (matches.length === 1) tune(matches[0]);
    else dial.choice = { number: n, tune };
  }

  /** Watching together: what plays keeps its last minute, for the others to repair theirs from. */
  together = false;
  /** Asked before a failed feed falls back to the next one: true keeps it on the failed feed. */
  onFallback: ((failed: LiveItem) => boolean) | null = null;
  /** The feed a fallback is tuning: the app's choice, not the user's. */
  fallingBack: string | null = null;

  /** When a feed fails, the next one of the same channel, saying so. */
  private fallback(item: LiveItem): (() => void) | undefined {
    const variants = item.variants;
    if (!variants || variants.length < 2) return undefined;
    const next = variants[variants.indexOf(variants.find((v) => v.id === item.id)!) + 1];
    if (!next) return undefined;
    return () => {
      // A late failure from the previous feed must not overtake a new selection.
      if (playPrompt.key !== null || this.onFallback?.(item)) return;
      player.notify(t('Feed failed: trying {name}', { name: next.channel.name }));
      this.fallingBack = next.id;
      void this.tune({ ...next, variants });
    };
  }

  /** A feed picked by hand: played now, and the one its channel plays from then on. */
  preferFeed(v: LiveItem, variants: LiveItem[] | undefined): LiveItem {
    library.feeds[channelKey(v.channel.name)] = v.id;
    library.persist('feeds');
    return { ...v, variants };
  }

  chooseFeed(v: LiveItem, variants: LiveItem[] | undefined) {
    void this.tune(this.preferFeed(v, variants));
  }

  /** Return to the exact previous feed, respecting source changes and parental locks. */
  previous = $derived.by(() => {
    const current = player.current?.item?.id;
    if (!current) return;
    const id = library.recents.find(id => id !== current && this.channels.some(c=>c.id===id));
    const row = this.lineup.find(c=>c.id===id||c.variants?.some(v=>v.id===id));
    const feed = row?.variants?.find(v=>v.id===id);
    return feed ? {...feed,variants:row?.variants} : row ?? this.channels.find(c => c.id === id);
  });

  private tunedAt = 0;

  async tune(item: LiveItem, options: TuneOptions = {}) {
    if (player.moving) return;
    if (options.wanted && !options.wanted()) return;
    if (locked(item.channel)) return widevine.blocked(item.channel.name, () => this.tune(item, options));
    const previous = player.current?.item;
    if (previous && this.tunedAt) library.watched(previous.id, (Date.now() - this.tunedAt) / 1000);
    this.tunedAt = Date.now();
    await this.startLive(item, options);
  }

  /** The channel's stream, played; a plugin waiting for the user keeps its prompt on screen and this is tried again. */
  private async startLive(item: LiveItem, options: TuneOptions): Promise<void> {
    const token = playPrompt.starting(item.id);
    const wanted = () => {
      if (!playPrompt.wanted(token)) return false;
      if (!options.wanted || options.wanted()) return true;
      playPrompt.done(item.id);
      return false;
    };
    try {
      const playable = await this.playable(item);
      if (!wanted()) return;
      playPrompt.done(item.id);
      player.play({ ...playable, transferred: options.transferred });
      if (options.fullscreen && !player.expanded) void player.expand();
    } catch (e) {
      if (!wanted()) return;
      if (options.transferred) {
        playPrompt.done(item.id);
        player.error = String(e);
        return;
      }
      const prompt = promptOf(e);
      if (prompt) return playPrompt.show(item.id, item.channel.name, prompt, () => this.startLive(item, options));
      playPrompt.done(item.id);
      if (protectedOff(e)) widevine.blocked(item.channel.name, () => this.tune(item, options));
      else player.error = String(e);
    }
  }
}

function categoriesOf(items: LiveItem[]): { key: string; label: string }[] {
  const labels = new Map<string, string>();
  for (const { channel } of items) {
    if (!channel.group) continue;
    const key = categoryKey(channel.group);
    if (!labels.has(key)) labels.set(key, library.categoryNames[key] ?? categoryLabel(channel.group));
  }
  const rank = new Map(library.categoryOrder.map((k, i) => [k, i]));
  return [...labels]
    .map(([key, label], i) => ({ key, label, i }))
    .sort((a, b) => (rank.get(a.key) ?? 1e6 + a.i) - (rank.get(b.key) ?? 1e6 + b.i))
    .map(({ key, label }) => ({ key, label }));
}

/** The country of a channel: its own prefix, or its category's. */
function countryOf(c: LiveItem): string | null {
  return splitCountry(c.channel.name).country ?? (c.channel.group ? splitCountry(c.channel.group).country : null);
}

export const store = new Store();
