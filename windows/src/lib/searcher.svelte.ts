import { tick } from 'svelte';
import { ratings } from './ratings.svelte';
import { t } from './i18n.svelte';
import { library } from './library.svelte';
import { categoryLabel, fold } from './lineup';
import { epgKey, type LiveItem, type MovieItem, type Programme, type SeriesItem } from './models';
import { player } from './player.svelte';
import { column, find, type Column, type Found, type Stale } from './search';
import { store } from './store.svelte';
import { decimal, displayName, hm, qualityTag, whenLabel } from './theme';

/** Folded names of everything searchable: built once, kept while the lists stay the same. */
interface Index {
  from: Inputs;
  live: Column<LiveItem>;
  tv: Column<{ item: LiveItem; p: Programme }>;
  movies: Column<MovieItem>;
  series: Column<SeriesItem>;
}
let cached: Index | null = null;
export type SearchScope = 'all' | 'live' | 'movies' | 'series';
const EMPTY: never[] = [];
const NO_GUIDE: Record<string, Programme[]> = {};

function inputs(scope: SearchScope) {
  const live = scope === 'all' || scope === 'live';
  const movies = scope === 'all' || scope === 'movies';
  const series = scope === 'all' || scope === 'series';
  const { paged } = store;
  return [
    live ? store.channels : EMPTY,
    live ? store.lineup : EMPTY,
    movies && !paged ? store.movies : EMPTY,
    series && !paged ? store.series : EMPTY,
    live ? store.guide : NO_GUIDE,
    // The backend searches the titles it keeps: these change when its answer would.
    movies && paged ? store.titleGroups.movies : null,
    series && paged ? store.titleGroups.series : null,
  ] as const;
}
type Inputs = ReturnType<typeof inputs>;
const same = (a: Inputs, b: Inputs) => a.every((value, i) => value === b[i]);

async function build(from: Inputs, closed: Stale): Promise<Index | null> {
  const [channels, lineup, films, shows, guide] = from;
  const programmes: { item: LiveItem; p: Programme }[] = [];
  for (let i = 0; i < lineup.length; i++) {
    const key = lineup[i].channel.epgId;
    if (key) for (const p of guide[epgKey(key)] ?? []) programmes.push({ item: lineup[i], p });
    if (i % 2000 === 1999) {
      await new Promise((r) => setTimeout(r));
      if (closed()) return null;
    }
  }
  const live = await column(channels, (i) => i.channel.name, closed);
  const tv = live && (await column(programmes, (x) => x.p.title, closed));
  const movies = tv && (await column(films, (i) => i.movie.name, closed));
  const series = movies && (await column(shows, (i) => i.series.name, closed));
  if (!live || !tv || !movies || !series || closed()) return null;
  cached = { from, live, tv, movies, series };
  return cached;
}

export type Kind = 'Live' | 'TV' | 'Movie' | 'Series';
/** `sub`: a second line (number, category, what is on); `badge`: the picture quality. */
export type Hit = { key: string; title: string; detail?: string; sub?: string; badge?: string | null } & (
  | { kind: 'Live'; item: LiveItem }
  | { kind: 'TV'; item: LiveItem; programme: Programme }
  | { kind: 'Movie'; item: MovieItem }
  | { kind: 'Series'; item: SeriesItem }
  | { kind: 'More'; of: Kind }
);

export function rateHit(hit: Hit) {
  const title = hit.kind === 'Movie' ? hit.item.movie : hit.kind === 'Series' ? hit.item.series : null;
  if (!title || !ratings.enabled) return;
  return (node: HTMLElement) => {
    let visible = false;
    const observer = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      if (visible) void ratings.load(title, () => visible);
    });
    observer.observe(node);
    return () => {
      visible = false;
      observer.disconnect();
    };
  };
}

const LIMITS: Record<Kind, number> = { Live: 12, TV: 8, Movie: 10, Series: 10 };
/** How many more results each "Show all" or "Show more" brings: a long list still stays bounded. */
const PAGE = 400;

interface Results {
  /** The folded query they answer. */
  q: string;
  live: Found<LiveItem>;
  /** Every airing found: which are shown depends on the time. */
  tv: Airing[];
  /** The kinds asked for in full, once per page. */
  kinds: Kind[];
  movies: Found<MovieItem>;
  series: Found<SeriesItem>;
}

const join = (...parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(' · ');
const stars = (rating: number | null) => (rating ? `★ ${decimal(rating)}` : null);

function programmeDetail(p: Programme, now: number) {
  if (p.end <= now) return join(whenLabel(p.start, now), t('replay'));
  return p.start <= now ? t('On now') : whenLabel(p.start, now);
}

type Airing = { item: LiveItem; p: Programme };
const airingKey = (item: LiveItem, p: Programme) => `${item.id}@${fold(p.title)}`;
/** On now, coming, or past and replayable. */
const available = (item: LiveItem, p: Programme, now: number) => p.end > now || store.canReplay(item, p, now);

/** On now, then what comes, then the past, latest first. */
const rankAt = (now: number) => ({ p }: Airing) => (p.end <= now ? 1e12 - p.start : Math.max(0, p.start - now));

/** One airing of a programme per channel: the one on now, else the next one, else the last one to replay. Soonest first. */
export function nearestAirings(list: Airing[], now: number): Airing[] {
  const rank = rankAt(now);
  const best = new Map<string, Airing>();
  for (const airing of list) {
    const key = airingKey(airing.item, airing.p);
    const known = best.get(key);
    if (!known || rank(airing) < rank(known)) best.set(key, airing);
  }
  return [...best.values()].sort((a, b) => rank(a) - rank(b));
}

/** The first `limit` airings, soonest first; those of the short list are always among them. */
function soonestAirings(list: Airing[], now: number, limit: number): Airing[] {
  const rank = rankAt(now);
  const bySoonest = (a: Airing, b: Airing) => rank(a) - rank(b);
  const short = new Set(nearestAirings(list, now).slice(0, LIMITS.TV));
  const others = list.filter((airing) => !short.has(airing)).sort(bySoonest);
  return [...short, ...others.slice(0, limit - short.size)].sort(bySoonest);
}

const pages = (kinds: Kind[], kind: Kind) => kinds.filter((k) => k === kind).length;

/** One field across channels, guide programmes, movies and series. Typing never waits for the search. */
export class Searcher {
  constructor(readonly scope: SearchScope = 'all') {}

  query = $state('');
  /** The kinds the user asked to see in full, once for each page. */
  expanded = $state<Kind[]>([]);
  /** The last search that finished: shown until the next one has. */
  results = $state.raw<Results | null>(null);
  busy = $state(false);
  /** Each search has a number; an older one stops as soon as a newer began. */
  private run = 0;
  private closed = false;
  // Only completed indexes are shared. Closing one palette must not abort another's build.
  private sources?: Inputs;
  private building?: { from: Inputs; index: Promise<Index | null> };

  private getIndex(from: Inputs) {
    if (cached && same(cached.from, from)) return cached;
    if (this.building && same(this.building.from, from)) return this.building.index;
    const index = build(from, () => this.closed || this.sources !== from);
    this.building = { from, index };
    return index;
  }

  /** The body of an `$effect`: searches again when the query or the expanded kinds change. */
  watch(): (() => void) | void {
    const q = fold(this.query.trim());
    if (q !== this.asked) {
      this.forget();
      this.expanded = [];
    }
    this.asked = q;
    const kinds = [...this.expanded];
    const id = ++this.run;
    if (!q) {
      this.results = null;
      this.busy = false;
      return;
    }
    // Read before the debounce so a new catalogue or guide retriggers the effect.
    const current = inputs(this.scope);
    if (!this.sources || !same(this.sources, current)) {
      this.sources = current;
      this.building = undefined;
      this.results = null;
    }
    const from = this.sources;
    this.busy = true;
    // A short pause after the last key: typing a word runs one search, not one per letter.
    const timer = setTimeout(() => void this.search(q, kinds, id, from), 120);
    return () => clearTimeout(timer);
  }

  /** The screen went away: what still runs stops. */
  close() {
    this.closed = true;
  }

  /** The query last searched for. */
  private asked = '';
  private entered: (() => void) | null = null;

  /** `act` on the results of what is typed: at once if they are there, else when they come, unless the query changes first. */
  enter(act: () => void) {
    const q = fold(this.query.trim());
    if (this.results?.q === q) act();
    else this.entered = act;
  }

  /** An Enter still waiting for its results is over: something else was chosen, or the search left. */
  forget() {
    this.entered = null;
  }

  private async answer() {
    await tick();
    const act = this.entered;
    this.entered = null;
    act?.();
  }

  private async search(q: string, kinds: Kind[], id: number, from: Inputs) {
    const stale = () => this.closed || id !== this.run;
    // As typed: the backend folds it as it folded the names.
    const text = this.query.trim();
    const ix = await this.getIndex(from);
    if (!ix || stale()) return;
    const limit = (k: Kind) => (pages(kinds, k) * PAGE || LIMITS[k]);
    const live = await find(ix.live, q, limit('Live'), stale);
    const tv = live && (await find(ix.tv, q, Infinity, stale, ({ item, p }) => available(item, p, store.now)));
    const kept = [ix.from[5], ix.from[6]].some(Boolean)
      ? await Promise.all([
          ix.from[5] && store.titles('movies', { text, limit: limit('Movie') }),
          ix.from[6] && store.titles('series', { text, limit: limit('Series') }),
        ])
      : null;
    if (stale()) return;
    const movies = tv && ((kept?.[0] as Found<MovieItem> | null) ?? (await find(ix.movies, q, limit('Movie'), stale)));
    const series = movies && ((kept?.[1] as Found<SeriesItem> | null) ?? (await find(ix.series, q, limit('Series'), stale)));
    if (!live || !tv || !movies || !series) return;
    this.results = { q, live, tv: tv.list, kinds, movies, series };
    this.busy = false;
    void this.answer();
  }

  private group<T>(kind: Kind, found: Found<T>, hit: (t: T) => Hit): Hit[] {
    const out = found.list.map(hit);
    const page = pages(this.results!.kinds, kind);
    const shown = found.list.length;
    const next = (page + 1) * PAGE;
    if (found.count > shown) {
      out.push({ kind: 'More', key: `more-${kind}-${page}`, of: kind, title: found.count <= next ? t('Show all {n}', { n: found.count }) : t('Show {n} more', { n: next - shown }) });
    }
    return out;
  }

  /** The airings found, by the clock: what ends gives its place to the next one. */
  private airings = $derived.by((): Found<Airing> => {
    if (!this.results) return { list: [], count: 0 };
    const { tv, kinds } = this.results;
    const { now } = store;
    const open = tv.filter(({ item, p }) => available(item, p, now));
    return { list: kinds.includes('TV') ? soonestAirings(open, now, pages(kinds, 'TV') * PAGE) : nearestAirings(open, now).slice(0, LIMITS.TV), count: open.length };
  });

  hits = $derived.by((): Hit[] => {
    const results = this.results;
    if (!results) return [];
    const now = store.now;
    // Several sources can carry the same name: say which one.
    const many = store.sources.length > 1;
    return [
      ...this.group('Live', results.live, (item) => ({
        kind: 'Live',
        key: item.id,
        item,
        title: displayName(item.channel.name),
        sub: join(item.channel.number !== null && String(item.channel.number), item.channel.group && categoryLabel(item.channel.group), store.nowNext(item.channel).now?.title),
        badge: qualityTag(item.channel.name),
        detail: many ? item.source.name : undefined,
      })),
      ...this.group('TV', this.airings, ({ item, p }) => ({
        kind: 'TV',
        key: results.kinds.includes('TV') ? `${item.id}@${p.start}` : airingKey(item, p),
        item,
        programme: p,
        title: p.title,
        sub: join(displayName(item.channel.name), item.channel.group && categoryLabel(item.channel.group)),
        badge: qualityTag(item.channel.name),
        detail: programmeDetail(p, now),
      })),
      ...this.group('Movie', results.movies, (item) => ({
        kind: 'Movie',
        key: item.id,
        item,
        title: item.movie.name,
        sub: join(item.movie.group && categoryLabel(item.movie.group), stars(ratings.value(item.movie))),
        detail: many ? item.source.name : undefined,
      })),
      ...this.group('Series', results.series, (item) => ({
        kind: 'Series',
        key: item.id,
        item,
        title: item.series.name,
        sub: join(item.series.group && categoryLabel(item.series.group), stars(ratings.value(item.series))),
        detail: many ? item.source.name : undefined,
      })),
    ];
  });

  /** The next page of a kind. */
  expand(kind: Kind) {
    this.forget();
    if (!this.busy) this.expanded = [...this.expanded, kind];
  }

  /** A programme found: replayed when past, reminded of when coming; true when it is on now, for the caller to tune. */
  programme(item: LiveItem, p: Programme, now = store.now): boolean {
    if (p.end <= now) {
      if (store.canReplay(item, p, now)) void store.playReplay(item, p);
    } else if (p.start > now) {
      library.toggleReminder({ channel: item.id, channelName: displayName(item.channel.name), title: p.title, start: p.start, end: p.end });
      player.notify(library.hasReminder(item.id, p.start) ? t('Reminder set for {time}', { time: hm(p.start) }) : t('Reminder cancelled'));
    } else return true;
    return false;
  }
}
