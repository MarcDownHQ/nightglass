import { plural, t } from './i18n.svelte';
import { Channel as IpcChannel, invoke } from '@tauri-apps/api/core';
import { SvelteSet } from 'svelte/reactivity';
import { artwork } from './artwork.svelte';
import { inOrder } from './episodeOrder';
import { episodeKey, episodeLabel, episodeLine, library, type SavedEpisode } from './library.svelte';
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
  type Movie,
  type Series,
  type SeriesItem,
  type Source,
  type TitleGroup,
  type TitleQuery,
} from './models';
import { options } from './options.svelte';
import { dial, nav } from './nav.svelte';
import { player, type Playable } from './player.svelte';
import { withoutOverlaps } from './epg';
import { errorText, promptOf, protectedOff, refusal, troubleOf, Withdrawn } from './errors';
import { displayName } from './theme';
import { playPrompt } from './playPrompt.svelte';
import { isViaHost } from './sync';
import { ANDROID, IOS } from './platform';
import { prefs } from './prefs';
import { failed, held, restored, said, type Failure } from './providerRefusals';
import { hiddenField, sameOrigin, sourceField } from './sourceField';
import { accountOf, dressed, optionsOf, withOptions } from './sourceOptions';
import { locked, widevine } from './widevine.svelte';

/** What a film or episode is, before its address is known. */
type Asked = Pick<Playable, 'id' | 'title' | 'subtitle' | 'media' | 'source'>;

/** How a film, an episode or a replay opens when nobody just picked it. */
interface Opening {
  /** Where it broke off. */
  from?: number;
  /** A retry, or the next episode at the end of one: full screen, reduced or in the mini player's window, as before it. */
  inPlace?: boolean;
}

interface TuneOptions {
  transferred?: boolean;
  fullscreen?: boolean;
  wanted?: () => boolean;
  /** Asked for by the host: the session's card says why it was refused. */
  led?: boolean;
  /** The app's choice: the next feed, or what played opened again. What was refused before stays as it is. */
  automatic?: boolean;
}

/** After a refusal, before the app signs in anywhere else. */
const SPACING = 3_000;
/** How long a source that neither signs in nor fails keeps the others waiting. */
const SIGN_IN = 10_000;

const pause = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

const guideOf = (id: string) => `${id}:guide`;
/** Whether the list kept from the last launch can stand for a new one: a plugin's links can be out of date, and a file costs nothing. */
const keeps = ({ provider, config }: Source) => ['xtream', 'm3u', 'stalker'].includes(provider) && !Object.values(config).some(onDisk);
const onDisk = (address: string) => /^(file:|content:|\/)/.test(address);

/** What the app opens again by itself is for nobody in particular: nothing makes it over but another choice. */
const always = () => true;

function noSetup(p: ProviderInfo) {
  return p.fields.every((f) => !f.required && f.kind !== 'secret' && f.default?.trim()) &&
    (p.presets.length === 0 || (p.presets.length === 1 && !Object.keys(p.presets[0].config).length));
}

/** The titles asked for again with a new catalogue, and the ones it still has. */
type Met = { [K in 'movies' | 'series']: { ids: Set<string>; list: Catalog[K] } };

const countOf = (catalog: Catalog, kind: 'movies' | 'series') => catalog.titles?.[kind].reduce((sum, [, n]) => sum + n, 0) ?? catalog[kind].length;

class Store {
  providers = $state.raw<ProviderInfo[]>([]);
  /** Those that are on. */
  sources = $state.raw<Source[]>([]);
  /** Those the viewer turned off: kept, shown nowhere but in the list of sources. */
  off = $state.raw<Source[]>([]);
  loadingSources = $state(true);
  catalogs = $state.raw<Record<string, Catalog>>({});
  loading = new SvelteSet<string>();
  filling = $derived(this.loadingSources || this.loading.size > 0);
  progress = $state<Record<string, Omit<CatalogProgress, 'live'>>>({});
  availableProviders = $derived(this.providers.filter((p) => p.fields.length > 0 || !noSetup(p) || !this.saved.some((s) => s.provider === p.id)));
  errors = $state<Record<string, string>>({});
  /** Sources whose plugin waits for the user (a sign-in on another device), by id. */
  prompts = $state<Record<string, Prompt>>({});
  /** Why the saved sources could not be read (keyring locked…): until the next launch, saving would replace them. */
  sourcesError = $state<string | null>(null);
  /** Programmes per normalised EPG id, sorted by start. */
  guide = $state.raw<Record<string, Programme[]>>({});
  /** Source the screens show; null means every source. */
  activeSource = $state<string | null>(prefs.get('activeSource'));
  /** Android: fewer live channels (French, known US and Spanish ones). On unless turned off in Sources. */
  reduced = $state(prefs.get('reducedCatalog') !== '0');

  /** Every source, on or off. */
  get saved(): Source[] {
    return [...this.sources, ...this.off];
  }

  private set saved(sources: Source[]) {
    this.sources = sources.filter((s) => !s.disabled);
    this.off = sources.filter((s) => s.disabled);
  }

  /** What the backend is told: nothing off Android, where it keeps every channel. */
  get reducedArg(): boolean | undefined {
    return ANDROID ? this.reduced : undefined;
  }

  setReduced(on: boolean) {
    this.reduced = on;
    prefs.set('reducedCatalog', on ? null : '0');
    // The kept lists and guides hold the channels of the other choice.
    for (const source of this.sources.filter((s) => s.provider === 'xtream')) {
      this.outdate(source.id);
      if (this.loading.has(source.id)) void this.refresh(source, true);
    }
    this.renew(this.sources);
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

  /** A channel by its id: its row in the lists, else from a source or a country not shown. */
  find(id: string): LiveItem | undefined {
    return this.lineup.find((c) => c.id === id || c.variants?.some((v) => v.id === id)) ?? this.channelsFrom(this.sources).find((c) => c.id === id);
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
      this.entries(source.id, 'movies')
        .filter((m) => !this.locking || !library.isLocked(m.group && categoryKey(m.group)))
        .map((movie): MovieItem => ({ id: source.id + movie.id, source, movie })),
    );
  }

  series = $derived(this.seriesFrom(this.visibleSources));
  /** No channel is left, and the small list may be why. */
  filteredOut = $derived(
    ANDROID && this.reduced && !this.filling && !this.lineup.length && this.visibleSources.some((s) => s.provider === 'xtream' && !this.errors[s.id]),
  );

  seriesFrom(sources: Source[]) {
    return sources.flatMap((source) =>
      this.entries(source.id, 'series')
        .filter((s) => !this.locking || !library.isLocked(s.group && categoryKey(s.group)))
        .map((series): SeriesItem => ({ id: source.id + series.id, source, series })),
    );
  }

  /**
   * The films and series met so far of the sources whose titles the backend keeps, besides the first ones their
   * catalogue came with: what was browsed, found or kept in the library. Apart from `catalogs`, or each page would
   * build the channels again.
   */
  private met = $state.raw<Record<string, { movies: Movie[]; series: Series[] }>>({});

  private entries<K extends 'channels' | 'movies' | 'series'>(id: string, kind: K): Catalog[K][number][] {
    const listed: Catalog[K][number][] = this.catalogs[id]?.[kind] ?? [];
    const met: Catalog[K][number][] | undefined = kind === 'channels' ? undefined : this.met[id]?.[kind as 'movies' | 'series'];
    return met?.length ? [...listed, ...met] : listed;
  }

  /** The backend keeps the films and series: `movies` and `series` are the ones met so far, `titles` finds the others. */
  paged = $derived(this.visibleSources.some((s) => this.catalogs[s.id]?.titles));

  /** The categories of the titles the backend keeps, without the locked ones. */
  titleGroups = $derived({ movies: this.groupsOf('movies'), series: this.groupsOf('series') });

  private groupsOf(kind: 'movies' | 'series'): TitleGroup[] {
    const counts = new Map<string | null, number>();
    for (const { id } of this.visibleSources) {
      for (const [group, n] of this.catalogs[id]?.titles?.[kind] ?? []) if (!this.barred({ group })) counts.set(group, (counts.get(group) ?? 0) + n);
    }
    return [...counts];
  }

  /** Names a title to the backend. */
  titleKey(item: MovieItem | SeriesItem) {
    return sourceCacheKey(item.source) + ('movie' in item ? item.movie : item.series).id;
  }

  /** What the backend finds among the titles it keeps for `sources`, and how many there are in all. */
  async titles(kind: 'movies' | 'series', query: TitleQuery, sources = this.visibleSources): Promise<{ list: (MovieItem | SeriesItem)[]; count: number }> {
    const skip = sources.flatMap(({ id }) => (this.catalogs[id]?.titles?.[kind] ?? []).flatMap(([group]) => (group && this.barred({ group }) ? [group] : [])));
    try {
      const { count, list } = await invoke<{ count: number; list: [number, Movie | Series][] }>('titles', { sources: sources.map(sourceCacheKey), kind, query: { ...query, skip } });
      const found = list.filter(([i]) => this.sources.includes(sources[i]));
      this.meet(kind, found.map(([i, title]) => [sources[i].id, title]));
      return {
        count,
        list: found.map(([i, title]) => {
          const source = sources[i];
          const id = source.id + title.id;
          return kind === 'movies' ? { id, source, movie: title as Movie } : { id, source, series: title as Series };
        }),
      };
    } catch (e) {
      console.error(`titles: ${e}`);
      return { list: [], count: 0 };
    }
  }

  /** The films or series of `sources` with this very name, those not met yet included. */
  named(kind: 'movies', name: string, sources: Source[]): Promise<MovieItem[]>;
  named(kind: 'series', name: string, sources: Source[]): Promise<SeriesItem[]>;
  async named(kind: 'movies' | 'series', name: string, sources: Source[]): Promise<(MovieItem | SeriesItem)[]> {
    if (sources.some((s) => this.catalogs[s.id]?.titles)) return (await this.titles(kind, { name }, sources)).list;
    return kind === 'movies' ? this.moviesFrom(sources) : this.seriesFrom(sources);
  }

  private meet(kind: 'movies' | 'series', titles: [string, Movie | Series][]) {
    const met = { ...this.met };
    let grown = false;
    for (const id of new Set(titles.map(([id]) => id))) {
      const known = new Set(this.entries(id, kind).map((e) => e.id));
      const added = titles.flatMap(([source, title]) => (source === id && !known.has(title.id) ? [title] : []));
      if (!added.length) continue;
      grown = true;
      const before = met[id] ?? { movies: [], series: [] };
      met[id] = { ...before, [kind]: [...before[kind], ...added] };
    }
    if (grown) this.met = met;
  }

  /** The titles met of `source` and those of the library, as the backend has them now that `catalog` came. */
  private async meetAgain(source: Source, catalog: Catalog) {
    const again = async <K extends 'movies' | 'series'>(kind: K) => {
      const listed = new Set(catalog[kind].map((e) => e.id));
      const ids = new Set([...this.entries(source.id, kind).map((e) => e.id), ...library.titlesOf(source.id)]);
      const asked = [...ids].filter((id) => !listed.has(id));
      if (!asked.length) return { ids, list: [] };
      const { list } = await invoke<{ list: [number, Catalog[K][number]][] }>('titles', { sources: [sourceCacheKey(source)], kind, query: { ids: asked } });
      return { ids, list: list.map(([, title]) => title) };
    };
    if (!catalog.titles) return;
    const [movies, series] = await Promise.all([again('movies'), again('series')]);
    return { movies, series };
  }

  /** On the minute and the half: what starts then is on for every label and every key at once. */
  private tick() {
    this.now = Date.now() / 1000;
    setTimeout(() => this.tick(), 30_000 - (Date.now() % 30_000));
  }

  async init() {
    this.tick();
    // Before any source is known: whatever asks for one from here on must find why it was left alone.
    this.failures = restored(prefs.json('refusals', {}));
    [this.providers, this.saved] = await Promise.all([
      invoke<ProviderInfo[]>('providers'),
      invoke<Source[]>('sources_load').catch((e) => {
        this.sourcesError = String(e);
        return [];
      }),
    ]);
    this.loadingSources = false;
    const dates = prefs.json<Record<string, number>>('refreshed', {});
    for (const key of this.off.flatMap(({ id }) => [id, guideOf(id)])) if (dates[key]) this.refreshed[key] = dates[key];
    // Last launch's catalogs and guides first, so the screens fill at once; then the network.
    await Promise.all(this.sources.map((s) => this.restore(s)));
    for (const { id } of this.sources) if (held(this.failures[id])) this.errors[id] = said(this.failures[id]);
    for (const key of Object.keys(this.failures)) this.missed.add(key);
    this.renew(this.sources);
    this.ready = true;
    // While the app stays open (a TV left on), catalogs and guides reload on their own.
    setInterval(() => this.refreshStale(), 10 * 60_000);
    setInterval(() => this.retryDue(), 60_000);
  }

  /** Unix ms of the last time each source's list, and its guide (`guideOf`), came. */
  private refreshed = $state<Record<string, number>>({});
  /** The lists and guides the provider did not give when last asked. */
  private missed = new Set<string>();

  /** Unix ms of the source's last list, none before the first. */
  updated(id: string): number | undefined {
    return this.refreshed[id];
  }

  private came(key: string) {
    this.refreshed[key] = Date.now();
    this.note(key, null);
    this.keepDates();
  }

  private keepDates() {
    const known = this.saved.flatMap(({ id }) => [id, guideOf(id)]);
    const dates = Object.fromEntries(known.flatMap((key) => (this.refreshed[key] ? [[key, this.refreshed[key]]] : [])));
    if (JSON.stringify(dates) !== JSON.stringify(prefs.json('refreshed', {}))) prefs.setJson('refreshed', dates);
  }

  private stale(key: string): boolean {
    const now = Date.now();
    const at = this.refreshed[key] ?? 0;
    return this.missed.has(key) || at > now || at <= (options.refreshHours ? now - options.refreshHours * 3_600_000 : 0);
  }

  /** What to ask of `source`, when the app may: a guide that failed or is out of date does not bring the list with it. */
  private due({ id }: Source): 'list' | 'guide' | undefined {
    const guide = guideOf(id);
    if (this.loading.has(id) || held(this.failures[id])) return;
    if (this.stale(id)) return 'list';
    if (this.catalogs[id]?.epgUrl && this.stale(guide) && !held(this.failures[guide]) && !this.guides.has(id)) return 'guide';
  }

  private outdate(id: string) {
    this.guides.delete(id);
    for (const key of [id, guideOf(id)]) delete this.refreshed[key];
    this.keepDates();
  }

  /** What is known of the requests for `id` is no longer true: it is another account. */
  private restart(id: string) {
    this.outdate(id);
    for (const key of [id, guideOf(id)]) this.note(key, null);
  }
  /** What sources and guides (`guideOf`) last failed with. Kept between launches: insisting can get a viewer's address blocked. */
  private failures = $state<Record<string, Failure>>({});

  /** Why the app does not ask for the source by itself, while it does not. */
  waiting(id: string): Failure | undefined {
    const failure = this.failures[id];
    return held(failure, this.now * 1000) ? failure : undefined;
  }

  /** Whether the provider turned the viewer away: only what they ask for themselves is worth another request. */
  refused(id: string): boolean {
    const failure = this.failures[id];
    return held(failure) && failure.kind !== 'network' && failure.kind !== 'server';
  }

  /** Keeps why `key` failed, or that it no longer does. A prompt or a plugin's own error is not one to wait after. */
  private note(key: string, error: unknown) {
    const trouble = error === null ? null : troubleOf(error);
    if (trouble) this.missed.add(key);
    else this.missed.delete(key);
    if (!trouble && !this.failures[key]) return;
    if (trouble) this.failures[key] = failed(trouble, this.failures[key]);
    else delete this.failures[key];
    prefs.setJson('refusals', this.failures);
  }

  /** The sources of a launch were asked for, but for those still fresh or left alone. */
  private ready = false;

  /** The network is back: what was out of reach is worth asking for again. */
  online() {
    if (!this.ready) return;
    const back = Object.keys(this.failures).filter((key) => this.failures[key].kind === 'network');
    for (const key of back) {
      this.note(key, null);
      this.missed.add(key);
    }
    this.renew(this.sources.filter((s) => back.includes(s.id) || back.includes(guideOf(s.id))));
    this.refreshStale();
  }

  /** Sources about to be asked, and the last of each account's. */
  private queued = new Set<string>();
  private queues = new Map<string, Promise<void>>();
  /** Told when a source being loaded has signed in. */
  private signedIn = new Map<string, () => void>();
  private door: Promise<void> = Promise.resolve();

  /**
   * Loads what is due by the app's own choice, except what is left alone. They sign in one after another, and an account saved at
   * several addresses is asked at one after another: panels block a viewer's address after refusals less than two seconds
   * apart, whichever account or address they are for.
   */
  private renew(sources: Source[]) {
    for (const asked of sources) {
      const { id, provider, config } = asked;
      if (this.queued.has(id) || !this.due(asked)) continue;
      const account = config.username ? JSON.stringify([provider, config.username]) : id;
      const turn = async () => {
        const before = this.door;
        let leave = () => {};
        this.door = new Promise((resolve) => (leave = resolve));
        await before;
        this.queued.delete(id);
        const source = this.sources.find((s) => s.id === id);
        const due = source && this.due(source);
        if (!due) return leave();
        const { epgUrl, channels } = this.catalogs[id] ?? {};
        const signedIn = new Promise<void>((resolve) => this.signedIn.set(id, resolve));
        const work = due === 'list' ? this.refresh(source, true) : this.loadGuide(source, epgUrl!, channels, true);
        const passed = async () => {
          await Promise.race([work, signedIn, pause(SIGN_IN)]);
          this.signedIn.delete(id);
          if (this.refused(due === 'list' ? id : guideOf(id))) await pause(SPACING);
          leave();
        };
        await Promise.all([work, passed()]);
      };
      this.queued.add(id);
      const work: Promise<void> = (this.queues.get(account)?.then(turn) ?? turn()).finally(() => {
        if (this.queues.get(account) === work) this.queues.delete(account);
      });
      this.queues.set(account, work);
    }
  }

  /** Whether the source's account allows one connection, or does not say how many. */
  private single(id: string) {
    const account = this.catalogs[id]?.account;
    return !!account && (account.maxConnections ?? 1) === 1;
  }

  /** How many streams the source's account allows at once, one when it does not say; none without an account or a limit. */
  limit(id: string): number | undefined {
    const account = this.catalogs[id]?.account;
    return (account && (account.maxConnections ?? 1)) || undefined;
  }

  /** Whether an account that turned a stream away has a connection left. Asked again once: a provider can be slow to count one out. */
  async free(source: Source): Promise<boolean> {
    for (const wait of [0, 5_000]) {
      await pause(wait);
      if (this.off.some((s) => s.id === source.id)) return false;
      const used = await invoke<{ active: number; max: number } | null>('connections', { source: this.sources.find((s) => s.id === source.id) ?? source });
      if (!used || used.active < used.max) return true;
    }
    return false;
  }

  /** The source of what plays. */
  private get playingFrom(): string | undefined {
    const playing = player.current;
    return playing?.source ?? (playing?.item ?? playing?.media?.item)?.source.id;
  }

  /** Whether the source's only connection is taken by what plays: its list and guide load after. */
  waits(id: string): boolean {
    return this.single(id) && this.playingFrom === id;
  }

  /** Asks for the sources whose wait after a failure is over, at the time `waitLine` said. */
  retryDue() {
    this.renew(this.sources.filter((s) => this.failures[s.id] || this.failures[guideOf(s.id)]));
  }

  refreshStale() {
    if (options.refreshHours) this.renew(this.sources);
  }

  private async restore(source: Source) {
    const { id } = source;
    const dates = options.refreshHours ? prefs.json<Record<string, number>>('refreshed', {}) : {};
    for (const key of [id, guideOf(id)]) delete this.refreshed[key];
    try {
      const [catalog, guide, written] = await Promise.all([
        invoke<Catalog | null>('catalog_cached', { source }),
        invoke<Record<string, Programme[]> | null>('guide_cached', { id: sourceCacheKey(source) }),
        invoke<[number | null, number | null] | null>('cached_at', { id: sourceCacheKey(source) }),
      ]);
      // An answer is written after its date: the app can have been closed in between.
      const [listed, guided] = [dates[id], dates[guideOf(id)]].map((date, i) => Math.min(date || 0, written?.[i] || 0));
      const met = catalog ? await this.meetAgain(source, catalog) : undefined;
      if (!this.sources.includes(source)) return;
      if (catalog && !this.catalogs[source.id]) {
        this.keep(source.id, catalog, met);
        this.mergeProgrammes(source.id, catalog);
        if (keeps(source) && listed) this.refreshed[id] = listed;
      }
      if (guide) {
        this.mergeGuide(source.id, guide);
        if (catalog?.epgUrl && !onDisk(catalog.epgUrl) && guided) this.refreshed[guideOf(id)] = guided;
      }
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

  /** `automatic`: the app's own choice, not the viewer's. */
  refresh(source: Source, automatic = false) {
    if (this.editing.has(source)) return Promise.resolve();
    const work = this.load(source, undefined, automatic).finally(() => {
      if (this.running.get(source.id) === work) this.running.delete(source.id);
    });
    this.running.set(source.id, work);
    return work;
  }

  private running = new Map<string, Promise<void>>();

  private barred(entry: { group?: string | null }) {
    return this.locking && library.isLocked(entry.group && categoryKey(entry.group));
  }

  /** Whether `item`, kept from an earlier list, can still be opened: its source is there, lists it or is being asked for its list, and no lock hides it. */
  has(item: LiveItem | MovieItem | SeriesItem): boolean {
    const source = this.sources.find((s) => s.id === item.source.id);
    if (!source) return false;
    const [kind, kept] = 'channel' in item ? (['channels', item.channel] as const) : 'movie' in item ? (['movies', item.movie] as const) : (['series', item.series] as const);
    const entry = this.entries(source.id, kind).find((e) => e.id === kept.id);
    if (this.barred(entry ?? kept)) return false;
    return !!entry || this.loading.has(source.id);
  }

  /**
   * `kept` and its source as they are now: something kept on screen, for a retry or in a grid outlives a change of
   * password, a removed source or a lock. A source whose list is missing is asked for it.
   */
  private async latest<K extends 'channels' | 'movies' | 'series'>(from: Source, kind: K, kept: Catalog[K][number]): Promise<{ source: Source; entry: Catalog[K][number] }> {
    const find = () => {
      const source = this.sources.find((s) => s.id === from.id);
      if (!source) throw new Withdrawn(t('This source was removed.'));
      const catalog = this.catalogs[from.id];
      const entry = this.entries(from.id, kind).find((e) => e.id === kept.id);
      if (this.barred(entry ?? kept)) throw new Withdrawn(t('This category is locked. Unlock it to watch.'));
      return { source, catalog, entry };
    };
    let { source, catalog, entry } = find();
    if (!entry && !catalog && !this.running.has(from.id) && !this.refused(from.id)) void this.refresh(source);
    while (!entry && this.running.has(from.id)) {
      await this.running.get(from.id);
      ({ source, catalog, entry } = find());
    }
    if (entry) return { source, entry };
    const prompt = this.prompts[from.id];
    if (prompt) throw { prompt };
    if (this.errors[from.id]) throw this.errors[from.id];
    throw new Withdrawn(t('This is no longer in the source.'));
  }

  /**
   * What `ask` answers for `kept`. Every address goes through here. An answer that comes after the source was edited,
   * the entry changed or a lock closed is dropped, and asked again when it still can be. An episode is in no list kept
   * here: `sameList` drops an answer older than a refresh, whatever the entry says.
   */
  private async address<K extends 'channels' | 'movies' | 'series', T>(from: Source, kind: K, kept: Catalog[K][number], ask: (source: Source, entry: Catalog[K][number]) => Promise<T>, sameList = false): Promise<T> {
    for (;;) {
      const { source, entry } = await this.latest(from, kind, kept);
      const answer = await ask(source, entry).then(
        (value) => () => value,
        (error: unknown) => () => {
          throw error;
        },
      );
      const now = await this.latest(from, kind, kept);
      if (now.source === source && (now.entry === entry || (!sameList && JSON.stringify(now.entry) === JSON.stringify(entry)))) return answer();
    }
  }

  private async load(source: Source, pending?: {
    active: () => boolean;
    resolve: (catalog?: Catalog) => void;
    reject: (error: unknown) => void;
  }, automatic = false) {
    const id = source.id;
    const request = Symbol();
    this.refreshes.set(id, request);
    const current = () => this.refreshes.get(id) === request;
    this.loading.add(id);
    delete this.progress[id];
    delete this.errors[id];
    let guideAfter: Catalog | undefined;
    const accept = (catalog: Catalog, met?: Met, partial = false) => {
      if (!current() || (pending && !pending.active())) return false;
      delete this.prompts[id];
      // One connection: the guide waits for the rest of the catalogue.
      if (partial && catalog.account && (catalog.account.maxConnections ?? 1) === 1) guideAfter = catalog;
      if (pending) {
        this.add(source, catalog, met, !guideAfter);
        pending.resolve(catalog);
        pending = undefined;
      } else {
        this.setCatalog(source, catalog, met, !guideAfter, automatic);
      }
      return true;
    };
    try {
      const progress = new IpcChannel<CatalogProgress>();
      progress.onmessage = ({ live, ...status }) => {
        if (!current()) return;
        // The viewer left the form: the rest of a list nobody keeps is not worth asking for.
        if (pending && !pending.active()) return void invoke('source_rest', { id: sourceCacheKey(source) });
        if (live) {
          this.signedIn.get(id)?.();
          const previous = this.catalogs[id];
          if (!accept(previous ? { ...live, movies: previous.movies, series: previous.series, titles: previous.titles } : live, undefined, true)) return;
        }
        this.progress[id] = status;
      };
      const catalog = await invoke<Catalog>('catalog', { source, reduced: this.reducedArg, automatic, progress });
      if (!current()) return;
      const met = await this.meetAgain(source, catalog);
      if (!current()) return;
      if (this.progress[id] && !pending) {
        this.keep(id, catalog, met);
      } else if (!accept(catalog, met)) return;
      this.came(id);
      if (!automatic) this.infos.delete(source);
      artwork.retry();
    } catch (e) {
      if (!current()) return;
      if (pending) {
        pending.reject(e);
        pending = undefined;
        return;
      }
      const prompt = promptOf(e);
      this.note(id, prompt ? null : e);
      if (prompt && this.sources.some((s) => s.id === id)) this.prompts[id] = prompt;
      else if (!prompt) {
        delete this.prompts[id];
        this.errors[id] = errorText(e);
      }
    } finally {
      if (pending && current() && !pending.active() && !this.sources.some((s) => s.id === id)) void invoke('cache_drop', { id: sourceCacheKey(source) });
      pending?.resolve();
      if (current()) {
        this.refreshes.delete(id);
        this.loading.delete(id);
        delete this.progress[id];
        if (guideAfter?.epgUrl && !this.refused(id) && this.sources.includes(source)) {
          void this.loadGuide(source, guideAfter.epgUrl, guideAfter.channels, automatic);
        }
      }
    }
  }

  /** Panels list a title once per category it is in: only the first keeps its id. */
  private keep(id: string, catalog: Catalog, met?: Met) {
    const { channels, movies, series } = catalog;
    if (met) {
      // What was met since they were asked for stays as it came.
      const since = <T extends { id: string }>(before: T[] | undefined, { ids, list }: { ids: Set<string>; list: T[] }, listed: T[]) => {
        const known = new Set(listed.map((e) => e.id));
        return [...list, ...(before ?? []).filter((e) => !ids.has(e.id) && !known.has(e.id))];
      };
      this.met = { ...this.met, [id]: { movies: since(this.met[id]?.movies, met.movies, movies), series: since(this.met[id]?.series, met.series, series) } };
    }
    this.catalogs = { ...this.catalogs, [id]: { ...catalog, channels: distinct(channels), movies: distinct(movies), series: distinct(series) } };
  }

  private setCatalog(source: Source, catalog: Catalog, met?: Met, guide = true, automatic = false) {
    this.guides.delete(source.id);
    this.keep(source.id, catalog, met);
    this.mergeProgrammes(source.id, catalog);
    if (guide && catalog.epgUrl) void this.loadGuide(source, catalog.epgUrl, catalog.channels, automatic);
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

  async loadGuide(source: Source, url: string, channels: Channel[], automatic = false) {
    if (this.editing.has(source)) return;
    const ids = channels.map((c) => library.epgOverrides[source.id + c.id] ?? c.epgId);
    const keys = [...new Set(ids.flatMap((id) => (id ? [epgKey(id)] : [])))];
    const key = guideOf(source.id);
    if (!keys.length || (automatic && (held(this.failures[key]) || !this.stale(key)))) return;
    const request = Symbol();
    this.guides.set(source.id, request);
    try {
      const guide = await invoke<Record<string, Programme[]>>('guide', { url, keys, cache: sourceCacheKey(source), agent: optionsOf(source).agent || null });
      if (this.guides.get(source.id) === request) {
        this.mergeGuide(source.id, guide);
        this.came(key);
      }
    } catch (e) {
      console.warn(`guide ${source.name}: ${errorText(e)}`);
      // Without a wait, a full disk would have the guide downloaded again every ten minutes.
      if (this.guides.get(source.id) === request) this.note(key, troubleOf(e) ? e : { message: errorText(e), provider: { kind: 'server' } });
    } finally {
      if (this.guides.get(source.id) === request) this.guides.delete(source.id);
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

  private forgetCatalog(id: string) {
    const { [id]: _, ...catalogs } = this.catalogs;
    const { [id]: __, ...met } = this.met;
    this.catalogs = catalogs;
    this.met = met;
  }

  addedMessage(id: string, catalog: Catalog) {
    const [movies, series] = [countOf(catalog, 'movies'), countOf(catalog, 'series')];
    if (!catalog.channels.length && (movies || series)) return t('Added · {movies} movies, {series} series', { movies, series });
    if (this.progress[id]) return plural(catalog.channels.length, '{n} channel ready', '{n} channels ready');
    return t('Added · {channels} channels, {movies} movies, {series} series', { channels: catalog.channels.length, movies, series });
  }

  private add(source: Source, catalog: Catalog, met?: Met, guide = true) {
    this.sources = [...this.sources, source];
    void this.save();
    this.setCatalog(source, catalog, met, guide);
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
    const sources = [...this.saved.filter((s) => !ids.has(s.id)), ...list];
    await invoke('sources_save', { sources });
    this.saved = sources;
    for (const id of ids) this.restart(id);
  }

  async editSource(original: Source, name: string, fields: Record<string, string>, options = optionsOf(original)) {
    const failed = () => Error(t('Could not save this source.'));
    const provider = this.provider(original);
    if (!provider || !name.trim() || this.sourcesError || !this.sources.includes(original)) throw failed();
    const config = withOptions(provider.id, original.config, options);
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
        await invoke('sources_save', { sources: this.saved.map(replace) });
        if (!this.sources.includes(original)) return;
        this.sources = this.sources.map(replace);
        this.refreshes.delete(id);
        this.guides.delete(id);
        delete this.prompts[id];
        delete this.progress[id];
        if (changed) {
          playPrompt.cancelFrom(id);
          this.forgetGuide(id);
          this.forgetCatalog(id);
          this.restart(id);
          void invoke('cache_drop', { id: sourceCacheKey(original) }).catch(() => {});
        } else if (optionsOf(updated).liveOnly !== optionsOf(original).liveOnly) {
          delete this.refreshed[id];
          this.keepDates();
        }
        void this.refresh(updated);
      });
    } catch {
      throw failed();
    } finally {
      this.editing.delete(original);
    }
  }

  /** What the source brought leaves the screens, and nothing more is asked of it. */
  private leave(source: Source) {
    this.refreshes.delete(source.id);
    this.guides.delete(source.id);
    this.forgetGuide(source.id);
    this.loading.delete(source.id);
    delete this.progress[source.id];
    delete this.errors[source.id];
    this.saved = this.saved.filter((s) => s.id !== source.id);
    this.forgetCatalog(source.id);
    delete this.prompts[source.id];
    playPrompt.cancelFrom(source.id);
    if (nav.openSeries?.source.id === source.id) nav.openSeries = null;
    if (this.activeSource === source.id) this.setActive(null);
    if (player.unopened?.item?.source.id === source.id) player.asking();
    if (this.playingFrom === source.id) player.stop(playPrompt.key !== null);
  }

  remove(source: Source) {
    this.leave(source);
    this.restart(source.id);
    void invoke('cache_drop', { id: sourceCacheKey(source) });
    void this.save();
  }

  /** Off, a source keeps its settings, its favorites and what it last gave. */
  turnOff(source: Source) {
    if (this.sourcesError || !this.sources.includes(source)) return;
    this.leave(source);
    this.off = [...this.off, { ...source, disabled: true }];
    void invoke('source_rest', { id: sourceCacheKey(source) });
    void this.save();
  }

  async turnOn(source: Source) {
    if (this.sourcesError || !this.off.includes(source)) return;
    const { disabled: _, ...on } = source;
    this.off = this.off.filter((s) => s !== source);
    this.sources = [...this.sources, on];
    void this.save();
    await this.restore(on);
    if (!this.sources.includes(on)) return;
    if (held(this.failures[on.id])) this.errors[on.id] = said(this.failures[on.id]);
    this.renew([on]);
  }

  /** Another source that is the same account, one that is on first. */
  twin(source: Source): Source | undefined {
    const account = accountOf(source);
    return account ? this.saved.find((s) => s.id !== source.id && accountOf(s) === account) : undefined;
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
      await this.writeSources(() => invoke<void>('sources_save', { sources: this.saved }));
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
        .filter((p) => installed.has(p.id) && noSetup(p) && !this.saved.some((s) => s.provider === p.id))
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
    return { url: channel.stream, headers: dressed(source, channel.headers), shared: false };
  }

  /** What a player opens for `item`: its own playback when it came with one. */
  async itemPlayback(item: LiveItem, shown?: number): Promise<Playback> {
    if (isViaHost(item) && this.relay) return this.relay(item);
    if (item.playback) return item.playback;
    return this.address(item.source, 'channels', item.channel, (source, channel) => this.playback(source, channel, shown));
  }

  prepareCast(item: LiveItem, id: string, wanted: () => boolean) {
    return this.address(item.source, 'channels', item.channel, async (source, channel) => {
      if (wanted()) await invoke('cast_prepare', { source, channel, id });
    });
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
      fresh: () => this.playable(item),
      free: () => this.free(item.source),
      reopen: this.retry(item, {}),
      shared,
    };
  }

  /** A past programme of a channel whose server keeps them, played like a film. */
  async playReplay(item: LiveItem, p: Programme, position?: number, opening: Opening = {}) {
    if (player.moving) return;
    const id = `replay:${item.id}:${p.start}`;
    const again = (inPlace = opening.inPlace) => this.playReplay(item, p, position, { ...opening, inPlace });
    if (locked(item.channel)) return this.barredFrom(id, p.title, again);
    const asked: Asked = { id, title: p.title, subtitle: t('{channel} · replay', { channel: item.channel.name }), media: { kind: 'replay', item, programme: p } };
    player.asking();
    const token = playPrompt.starting(id, item.source.id, p.title);
    try {
      const { url, headers, drm, tracks, chapters } = await this.address(item.source, 'channels', item.channel, (source, channel) =>
        invoke<Playback>('catchup_url', { source, channel, start: p.start, end: p.end }),
      );
      if (!playPrompt.wanted(token)) return;
      playPrompt.done(id);
      player.play({
        ...asked,
        start: position ?? opening.from,
        free: () => this.free(item.source),
        reopen: (from) => this.playReplay(item, p, undefined, { from, inPlace: true }),
        url,
        headers,
        drm,
        tracks,
        live: false,
        chapters,
      });
      if (!opening.inPlace) void player.expand();
    } catch (e) {
      if (position !== undefined && playPrompt.wanted(token)) playPrompt.done(id);
      else if (playPrompt.wanted(token)) this.unavailable(e, (error) => t('Replay unavailable: {error}', { error }), id, p.title, again, asked);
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
    return request === this.vodRequest && (player.current === playing || !player.current);
  }

  /**
   * A movie's or an episode's playback, from its provider (which checks a stored link); null once said why not, or when
   * overtaken. `key` stays asked for until its caller plays it: nothing else may start in between.
   */
  private async vod(source: Source, ask: (wanted: () => boolean) => Promise<Playback>, key: string, again: ((inPlace?: boolean) => Promise<void>) | undefined, asked: Asked): Promise<Playback | null> {
    if (player.moving) return null;
    const request = ++this.vodRequest;
    const playing = player.current;
    player.asking();
    const token = playPrompt.starting(key, source.id, asked.title);
    const wanted = () => {
      if (!playPrompt.wanted(token)) return false;
      if (this.stillWanted(request, playing)) return true;
      playPrompt.done(key);
      return false;
    };
    try {
      const playback = await ask(() => playPrompt.wanted(token));
      return wanted() ? playback : null;
    } catch (e) {
      if (!wanted()) return null;
      if (!again) playPrompt.done(key);
      else this.unavailable(e, (error) => t('Playback unavailable: {error}', { error }), key, asked.title, again, asked);
      return null;
    }
  }

  /**
   * Why `key` can't play. A plugin waiting for the user keeps its prompt on screen and tries `again` until it plays;
   * an encrypted stream offers to turn protected content on and play `again`.
   */
  private unavailable(e: unknown, said: (error: string) => string, key: string, title: string, again: (inPlace?: boolean) => Promise<void>, asked: Asked) {
    const prompt = promptOf(e);
    if (prompt) return playPrompt.show(key, title, prompt, again);
    playPrompt.done(key);
    if (protectedOff(e)) return this.blocked(key, title, again);
    if (player.finished) return player.refuse(errorText(e), { ...asked, url: '', live: false, again: () => again(true) });
    player.abandoned();
    player.deny(said(errorText(e)));
  }

  /** A choice that needs protected content turned on is still the last one: what was opening before it does not open. */
  barredFrom(key: string, title: string, again: () => Promise<void>, asker?: () => boolean) {
    player.asking();
    playPrompt.cancel();
    this.blocked(key, title, again, asker);
  }

  /** What the open window about protected content was opened for, and what `playPrompt` knows of who asked. */
  private unprotected = $state.raw<{ key: string; asker?: () => boolean } | null>(null);

  /** What the user asked for and neither plays nor was given up: still opening, or waiting for protected content. */
  get choosing(): string | null {
    if (playPrompt.key !== null && !playPrompt.automatic) return playPrompt.key;
    return widevine.waiting && this.unprotected && !this.unprotected.asker ? this.unprotected.key : null;
  }

  /** What was asked for, by the user or not, and neither plays nor was given up. */
  get pending(): string | null {
    return playPrompt.key ?? (widevine.waiting ? (this.unprotected?.key ?? null) : null);
  }

  opening(id: string): boolean {
    return this.pending === id;
  }

  /** What was asked for will not open: what had ended before it goes, unless something else is on its way. */
  givenUp() {
    if (this.pending === null) player.abandoned();
  }

  /** What was opening by itself, for something that is over, is given up, and so is its refusal. */
  lapse() {
    player.lapse();
    if (playPrompt.lapsed) playPrompt.dismiss();
    const asker = widevine.waiting && this.unprotected?.asker;
    if (asker && !asker() && widevine.step !== 'installing') widevine.close();
  }

  /** `again` once protected content is on, unless something else was asked for since. */
  private blocked(key: string, title: string, again: () => Promise<void>, asker?: () => boolean) {
    player.abandoned();
    this.unprotected = { key, asker };
    const { request } = playPrompt;
    widevine.blocked(title, () => playPrompt.wanted(request) && void again());
  }

  /** From where it was left, unless `fromStart`. */
  async playMovie(item: MovieItem, fromStart = false, position?: number, opening: Opening = {}) {
    if (player.moving) return;
    const { id, source, movie } = item;
    const again = (inPlace = opening.inPlace) => this.playMovie(item, fromStart, position, { ...opening, inPlace });
    if (locked(movie)) return this.barredFrom(id, movie.name, again);
    if (fromStart && player.restart(id)) return void player.expand();
    const asked: Asked = { id, title: movie.name, subtitle: movie.group ?? '', media: { kind: 'movie', item } };
    const playback = await this.vod(source, () => this.address(source, 'movies', movie, (source, movie) => invoke<Playback>('movie_url', { source, movie })), id, position === undefined ? again : undefined, asked);
    if (!playback) return;
    const resume = { kind: 'movie' as const, id };
    playPrompt.done(id);
    player.play({
      ...asked,
      url: playback.url,
      headers: playback.headers,
      drm: playback.drm,
      tracks: playback.tracks,
      live: false,
      start: position ?? opening.from ?? (fromStart ? 0 : library.startAt(id)),
      free: () => this.free(source),
      reopen: (from) => this.playMovie(item, false, undefined, { from, inPlace: true }),
      onprogress: (t, d, final) => library.record(id, resume, t, d, final),
      chapters: playback.chapters,
    }, fromStart);
    if (!opening.inPlace) void player.expand();
  }

  /** `saved` as its source lists it now: a saved episode knows no address, a kept one may know an old one. */
  async playEpisode(item: SeriesItem, saved: SavedEpisode, fromStart = false, position?: number, opening: Opening = {}) {
    if (player.moving) return;
    const again = (inPlace = opening.inPlace) => this.playEpisode(item, saved, fromStart, position, { ...opening, inPlace });
    const id = episodeKey(item.id, saved);
    if (locked(saved)) return this.barredFrom(id, saved.title, again);
    if (fromStart && player.restart(id)) return void player.expand();
    const { source, series } = item;
    const about = (episode: Episode | SavedEpisode) => ({ id, source: source.id, title: episode.title, subtitle: [series.name, episodeLabel(episode)].filter(Boolean).join(' · ') });
    let episodes: Episode[] = [];
    let i = -1;
    const find = (list: Episode[]) => {
      episodes = list;
      i = episodes.findIndex((e) => e.id === saved.id);
      if (i < 0) throw new Withdrawn(t('This is no longer in the source.'));
      return JSON.stringify(episodes[i]);
    };
    const playback = await this.vod(source, (wanted) => this.address(source, 'series', series, async (source, series) => {
      try {
        for (;;) {
          const asked = find(await this.listing(item.id, source, series));
          if (!wanted()) throw new Withdrawn(saved.title);
          const playback = await invoke<Playback>('episode_url', { source, series, episode: episodes[i] });
          // Its page can have listed the series again meanwhile.
          if (find(this.known(item.id, source, series) ?? episodes) === asked) return playback;
        }
      } catch (e) {
        // Refused or missing: the next attempt starts from a new list.
        this.relist(item.id);
        throw e;
      }
    }, true), id, position === undefined ? again : undefined, about(saved));
    if (!playback) return;
    const episode = episodes[i];
    const next = episodes[i + 1];
    const resume = { kind: 'episode' as const, series: item.id, episode };
    playPrompt.done(id);
    player.play({
      ...about(episode),
      media: { kind: 'episode', item, episode },
      url: playback.url,
      headers: playback.headers,
      drm: playback.drm,
      tracks: playback.tracks,
      live: false,
      start: position ?? opening.from ?? (fromStart ? 0 : library.startAt(id)),
      free: () => this.free(source),
      reopen: (from) => {
        this.relist(item.id);
        return this.playEpisode(item, saved, false, undefined, { from, inPlace: true });
      },
      onprogress: (t, d, final) => library.record(id, resume, t, d, final),
      next: next && {
        title: episodeLine(next),
        play: () => void this.playEpisode(item, next, false, undefined, { inPlace: true }),
      },
      chapters: playback.chapters,
    }, fromStart);
    if (!opening.inPlace) void player.expand();
  }

  /** The last series listed: the next episode follows without asking again, until its source is edited or refreshed. */
  private listed: { id: string; source: Source; series: Series; episodes: Episode[] } | null = null;
  private listings = 0;

  /** The series whose listed episodes did not play: asked for again, whatever was kept. */
  private doubted = new Set<string>();

  private relist(id: string) {
    this.listed = null;
    this.doubted.add(id);
  }

  private known(id: string, source: Source, series: Series): Episode[] | null {
    const { listed } = this;
    return listed?.id === id && listed.source === source && listed.series === series ? listed.episodes : null;
  }

  private async listing(id: string, source: Source, series: Series, fresh = false): Promise<Episode[]> {
    const before = this.known(id, source, series);
    if (!fresh && before) return before;
    const request = ++this.listings;
    const episodes = inOrder(distinct(await invoke<Episode[]>('episodes', { source, series, again: this.doubted.delete(id) })));
    // A list asked for after this one, and here before it, is the newer of the two.
    if (request !== this.listings) return this.known(id, source, series) ?? episodes;
    this.listed = { id, source, series, episodes };
    return episodes;
  }

  /** In the order they are watched: the pages, the next one to play and the end of an episode all follow it. */
  episodes({ id, source, series }: SeriesItem): Promise<Episode[]> {
    return this.address(source, 'series', series, (source, series) => this.listing(id, source, series, true));
  }

  private infos = new WeakMap<Source, Map<string, Promise<Info>>>();

  /** What the provider says about a film: asked once, then kept. A failed ask is not kept. */
  movieInfo({ source, movie }: MovieItem): Promise<Info> {
    return this.info(source, `movie:${movie.id}`, () => this.address(source, 'movies', movie, (source, movie) => invoke<Info>('movie_info', { source, movie })));
  }

  seriesInfo({ source, series }: SeriesItem): Promise<Info> {
    return this.info(source, `series:${series.id}`, () => this.address(source, 'series', series, (source, series) => invoke<Info>('series_info', { source, series })));
  }

  private info(source: Source, key: string, ask: () => Promise<Info>): Promise<Info> {
    if (this.refused(source.id)) return Promise.reject(this.errors[source.id] ?? said(this.failures[source.id]));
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
  /** Where a channel that comes through the host plays now: its address changes each time the host passes it on again. */
  relay: ((item: LiveItem) => Promise<Playback>) | null = null;
  /** Asked before a failed feed falls back to the next one: true keeps it on the failed feed. */
  onFallback: ((failed: LiveItem) => boolean) | null = null;
  /** The channel the app is tuning by itself: the next feed, or what played opened again. */
  fallingBack: string | null = null;

  /** When a feed fails, the next one of the same channel, saying so. */
  private fallback(item: LiveItem): Playable['fallback'] {
    const variants = item.variants;
    if (!variants || variants.length < 2) return undefined;
    const others = variants.slice(variants.findIndex((v) => v.id === item.id) + 1);
    if (!others.length) return undefined;
    return (error) => {
      // Its other feeds are on the account that was just refused.
      if (refusal(error) && item.source.config.username) return false;
      // A late failure from the previous feed must not overtake a new selection.
      if (playPrompt.key !== null || this.onFallback?.(item)) return true;
      const next = others.find((v) => this.has(v));
      if (!next) return false;
      player.trying(t('Feed failed: trying {name}', { name: next.channel.name }));
      void this.tune({ ...next, variants }, { automatic: true });
      return true;
    };
  }

  /** The feeds of the channel `item` plays from. */
  feedsOf(item: LiveItem): LiveItem[] {
    return (item.variants ?? this.rowOf(item).variants ?? []).filter((v) => this.has(v));
  }

  /** The channel a feed belongs to, as the lists show it: a fallback or a hand-picked feed keeps its name, number and guide. */
  rowOf(item: LiveItem): LiveItem {
    return this.lineup.find((row) => row.id === item.id || row.variants?.some((v) => v.id === item.id)) ?? item;
  }

  /** The source has no channel here, and the small list may be why. */
  emptied(id: string): boolean {
    const cat = this.catalogs[id];
    const xtream = this.sources.some((s) => s.id === id && s.provider === 'xtream');
    return ANDROID && this.reduced && xtream && !!cat && !this.loading.has(id) && !this.errors[id] && !cat.channels.length;
  }

  contents(id: string): string {
    const cat = this.catalogs[id];
    const [movies, series] = cat ? [countOf(cat, 'movies'), countOf(cat, 'series')] : [0, 0];
    const parts = [movies && plural(movies, '{n} movie', '{n} movies'), series && plural(series, '{n} series', '{n} series')].filter(Boolean);
    if (cat?.channels.length || !parts.length || this.emptied(id)) parts.unshift(plural(cat?.channels.length ?? 0, '{n} channel', '{n} channels'));
    return parts.join(' · ');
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

  /** The channel to open fullscreen once it plays. */
  private fullscreenFor: string | null = null;

  /** What plays, fullscreen; `item` once it plays when it is still being opened. */
  expand(item: LiveItem) {
    if (playPrompt.key === item.id) this.fullscreenFor = item.id;
    else void player.expand();
  }

  async tune(item: LiveItem, options: TuneOptions = {}): Promise<void> {
    if (player.moving) return;
    if (options.wanted && !options.wanted()) return;
    this.fallingBack = options.automatic ? item.id : null;
    if (!options.automatic) {
      player.asking();
      this.fullscreenFor = null;
    }
    if (locked(item.channel)) return this.barredFrom(item.id, item.channel.name, () => this.tune(item, options), options.wanted);
    const previous = player.current?.item;
    if (previous && this.tunedAt && !player.current?.again) library.watched(previous.id, (Date.now() - this.tunedAt) / 1000);
    this.tunedAt = Date.now();
    await this.startLive(item, options);
  }

  /** `item` as the player shows it when its stream was refused. */
  private unopened(item: LiveItem, options: TuneOptions): Playable {
    const { channel } = item;
    return {
      id: item.id,
      title: channel.name,
      subtitle: this.nowNext(channel).now?.title ?? channel.group ?? '',
      url: '',
      live: true,
      number: channel.number ?? undefined,
      item,
      transferred: options.transferred,
      again: this.retry(item, options),
    };
  }

  /** `item` asked for again, by hand unless `automatic`. What it was opened for, a host to follow or full screen, may be over. */
  private retry(item: LiveItem, options: TuneOptions) {
    return (_start?: number, automatic = false) => this.tune(item, {
      transferred: false,
      fullscreen: options.fullscreen && !player.current,
      wanted: options.wanted?.() && (automatic || options.wanted !== always) ? options.wanted : automatic ? always : undefined,
      led: options.led && options.wanted?.(),
      automatic,
    });
  }

  /** The place in `rows` of the channel last asked for, still opening or refused, or of the one that plays: fast steps add up. */
  standing(rows: LiveItem[]): number {
    const at = (id: string | null | undefined) => (id ? rows.findIndex((row) => row.id === id || row.variants?.some((v) => v.id === id)) : -1);
    const { key } = playPrompt;
    const asked = at(key !== null && key === this.fallingBack ? (player.refused ?? key) : (key ?? player.refused));
    return asked < 0 ? at(player.current?.item?.id) : asked;
  }

  /** The channel's stream, played; a plugin waiting for the user keeps its prompt on screen and this is tried again. */
  private async startLive(item: LiveItem, options: TuneOptions): Promise<void> {
    const token = playPrompt.starting(item.id, item.source.id, item.channel.name, options.wanted);
    const wanted = () => {
      if (!playPrompt.wanted(token)) return false;
      if (!options.wanted || options.wanted()) return true;
      playPrompt.done(item.id);
      player.abandoned();
      return false;
    };
    try {
      const playable = await this.playable(item);
      if (!wanted()) return;
      playPrompt.done(item.id);
      player.play({ ...playable, transferred: options.transferred, reopen: this.retry(item, options) }, false, options.automatic);
      if ((options.fullscreen || this.fullscreenFor === item.id) && !player.expanded) void player.expand();
      this.fullscreenFor = null;
    } catch (e) {
      if (!wanted()) return;
      if (options.transferred) {
        playPrompt.done(item.id);
        player.refuse(errorText(e), this.unopened(item, options));
        return;
      }
      const prompt = promptOf(e);
      if (prompt) return playPrompt.show(item.id, displayName(item.channel.name), prompt, () => this.startLive(item, options));
      playPrompt.done(item.id);
      if (protectedOff(e)) this.blocked(item.id, item.channel.name, () => this.tune(item, options), options.wanted);
      else player.refuse(errorText(e), this.unopened(item, options), options.led ? options.wanted : null, options.automatic);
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
function distinct<T extends { id: string }>(items: T[]): T[] {
  const seen = new Set<string>();
  const kept = items.filter(({ id }) => !seen.has(id) && seen.add(id));
  return kept.length === items.length ? items : kept;
}

function countryOf(c: LiveItem): string | null {
  return splitCountry(c.channel.name).country ?? (c.channel.group ? splitCountry(c.channel.group).country : null);
}

export const store = new Store();
if (typeof document !== 'undefined') addEventListener('online', () => store.online());
player.pending = () => store.pending !== null;
widevine.onClose = () => store.givenUp();
playPrompt.onDismiss = () => {
  store.fallingBack = null;
  store.givenUp();
};
