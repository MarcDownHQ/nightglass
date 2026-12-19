import { ratings } from './ratings.svelte';
import { dateLocale, t } from './i18n.svelte';
import { library } from './library.svelte';
import { categoryLabel, fold } from './lineup';
import { epgKey, type LiveItem, type MovieItem, type Programme, type SeriesItem } from './models';
import { player } from './player.svelte';
import { column, find, type Column, type Found, type Stale } from './search';
import { store } from './store.svelte';
import { displayName, hm, qualityTag } from './theme';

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
  return [
    live ? store.channels : EMPTY,
    live ? store.lineup : EMPTY,
    scope === 'all' || scope === 'movies' ? store.movies : EMPTY,
    scope === 'all' || scope === 'series' ? store.series : EMPTY,
    live ? store.guide : NO_GUIDE,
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
  | { kind: 'More'; of: Kind; count: number }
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
/** "Show all": a long list still stays bounded. */
const ALL = 400;

interface Results {
  live: Found<LiveItem>;
  tv: Found<{ item: LiveItem; p: Programme }>;
  movies: Found<MovieItem>;
  series: Found<SeriesItem>;
}

const join = (...parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(' · ');
const stars = (rating: number | null) => (rating ? `★ ${rating.toFixed(1)}` : null);

function programmeDetail(p: Programme, now: number) {
  if (p.end <= now) return t('replay');
  if (p.start <= now) return t('now');
  const start = new Date(p.start * 1000);
  if (start.toDateString() === new Date(now * 1000).toDateString()) return hm(p.start);
  return start.toLocaleDateString(dateLocale(), { weekday: 'short' }) + ' ' + hm(p.start);
}

/** One field across channels, guide programmes, movies and series. Typing never waits for the search. */
export class Searcher {
  constructor(readonly scope: SearchScope = 'all') {}

  query = $state('');
  /** The kinds the user asked to see in full. */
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

  private async search(q: string, kinds: Kind[], id: number, from: Inputs) {
    const stale = () => this.closed || id !== this.run;
    const ix = await this.getIndex(from);
    if (!ix || stale()) return;
    const limit = (k: Kind) => (kinds.includes(k) ? ALL : LIMITS[k]);
    const now = store.now;
    const live = await find(ix.live, q, limit('Live'), stale);
    // Programmes on now, coming, or past and replayable.
    const tv = live && (await find(ix.tv, q, limit('TV'), stale, ({ item, p }) => p.end > now || store.canReplay(item, p)));
    const movies = tv && (await find(ix.movies, q, limit('Movie'), stale));
    const series = movies && (await find(ix.series, q, limit('Series'), stale));
    if (!live || !tv || !movies || !series) return;
    this.results = { live, tv, movies, series };
    this.busy = false;
  }

  private group<T>(kind: Kind, found: Found<T>, hit: (t: T) => Hit): Hit[] {
    const out = found.list.map(hit);
    const count = Math.min(ALL, found.count);
    if (count > found.list.length) {
      out.push({ kind: 'More', key: `more-${kind}`, of: kind, count, title: t('Show {n}', { n: count }) });
    }
    return out;
  }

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
      ...this.group('TV', results.tv, ({ item, p }) => ({
        kind: 'TV',
        key: `${item.id}@${p.start}`,
        item,
        programme: p,
        title: p.title,
        sub: join(displayName(item.channel.name), item.channel.group && categoryLabel(item.channel.group)),
        badge: qualityTag(item.channel.name),
        detail: programmeDetail(p, now),
      })).filter((hit) => hit.kind !== 'TV' || hit.programme.end > now || store.canReplay(hit.item, hit.programme, now)),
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

  /** "Show all N" of a kind. */
  expand(kind: Kind) {
    if (!this.expanded.includes(kind)) this.expanded = [...this.expanded, kind];
  }

  /** A programme found: replayed when past, reminded of when coming; true when it is on now, for the caller to tune. */
  programme(item: LiveItem, p: Programme, now = Date.now() / 1000): boolean {
    if (p.end <= now) {
      if (store.canReplay(item, p, now)) void store.playReplay(item, p);
    } else if (p.start > now) {
      library.toggleReminder({ channel: item.id, channelName: displayName(item.channel.name), title: p.title, start: p.start, end: p.end });
      player.notify(library.hasReminder(item.id, p.start) ? t('Reminder set for {time}', { time: hm(p.start) }) : t('Reminder cancelled'));
    } else return true;
    return false;
  }
}
