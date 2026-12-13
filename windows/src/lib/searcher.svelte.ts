import { dateLocale, t } from './i18n.svelte';
import { library } from './library.svelte';
import { categoryLabel, fold } from './lineup';
import type { LiveItem, MovieItem, Programme, SeriesItem } from './models';
import { player } from './player.svelte';
import { column, find, type Column, type Found, type Stale } from './search';
import { store } from './store.svelte';
import { displayName, hm, qualityTag } from './theme';

/** Folded names of everything searchable: built once, kept while the lists stay the same. */
interface Index {
  from: unknown[];
  live: Column<LiveItem>;
  tv: Column<{ item: LiveItem; p: Programme }>;
  movies: Column<MovieItem>;
  series: Column<SeriesItem>;
}
let cached: Index | null = null;
let building: Promise<Index | null> | null = null;

function getIndex(closed: Stale): Promise<Index | null> {
  const from = [store.channels, store.lineup, store.movies, store.series, store.guide];
  if (cached && cached.from.every((x, i) => x === from[i])) return Promise.resolve(cached);
  building ??= build(from, closed).finally(() => (building = null));
  return building;
}

async function build(from: unknown[], closed: Stale): Promise<Index | null> {
  const lineup = store.lineup;
  const programmes: { item: LiveItem; p: Programme }[] = [];
  for (let i = 0; i < lineup.length; i++) {
    for (const p of store.programmes(lineup[i].channel)) programmes.push({ item: lineup[i], p });
    if (i % 2000 === 1999) {
      await new Promise((r) => setTimeout(r));
      if (closed()) return null;
    }
  }
  const live = await column(store.channels, (i) => i.channel.name, closed);
  const tv = live && (await column(programmes, (x) => x.p.title, closed));
  const movies = tv && (await column(store.movies, (i) => i.movie.name, closed));
  const series = movies && (await column(store.series, (i) => i.series.name, closed));
  if (!live || !tv || !movies || !series) return null;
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

/** One field across channels, guide programmes, movies and series. Typing never waits for the search. */
export class Searcher {
  query = $state('');
  /** The kinds the user asked to see in full. */
  expanded = $state<Kind[]>([]);
  /** The last search that finished: shown until the next one has. */
  results = $state.raw<Results | null>(null);
  busy = $state(false);
  /** Each search has a number; an older one stops as soon as a newer began. */
  private run = 0;
  private closed = false;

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
    this.busy = true;
    // A short pause after the last key: typing a word runs one search, not one per letter.
    const timer = setTimeout(() => void this.search(q, kinds, id), 120);
    return () => clearTimeout(timer);
  }

  /** The screen went away: what still runs stops. */
  close() {
    this.closed = true;
  }

  private async search(q: string, kinds: Kind[], id: number) {
    const stale = () => this.closed || id !== this.run;
    const ix = await getIndex(() => this.closed);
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
    if (found.count > found.list.length) {
      out.push({ kind: 'More', key: `more-${kind}`, of: kind, count: found.count, title: t('Show all {n}', { n: found.count }) });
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
        detail:
          p.start <= now && p.end > now
            ? t('now')
            : p.end <= now
              ? t('replay')
              : new Date(p.start * 1000).toDateString() === new Date(now * 1000).toDateString()
                ? hm(p.start)
                : new Date(p.start * 1000).toLocaleDateString(dateLocale(), { weekday: 'short' }) + ' ' + hm(p.start),
      })),
      ...this.group('Movie', results.movies, (item) => ({
        kind: 'Movie',
        key: item.id,
        item,
        title: item.movie.name,
        sub: join(item.movie.group && categoryLabel(item.movie.group), stars(item.movie.rating)),
        detail: many ? item.source.name : undefined,
      })),
      ...this.group('Series', results.series, (item) => ({
        kind: 'Series',
        key: item.id,
        item,
        title: item.series.name,
        sub: join(item.series.group && categoryLabel(item.series.group), stars(item.series.rating)),
        detail: many ? item.source.name : undefined,
      })),
    ];
  });

  /** "Show all N" of a kind. */
  expand(kind: Kind) {
    this.expanded = [...this.expanded, kind];
  }

  /** A programme found: replayed when past, reminded of when coming; true when it is on now, for the caller to tune. */
  programme(item: LiveItem, p: Programme): boolean {
    if (p.end <= store.now) void store.playReplay(item, p);
    else if (p.start > store.now) {
      library.toggleReminder({ channel: item.id, channelName: displayName(item.channel.name), title: p.title, start: p.start, end: p.end });
      player.notify(library.hasReminder(item.id, p.start) ? t('Reminder set for {time}', { time: hm(p.start) }) : t('Reminder cancelled'));
    } else return true;
    return false;
  }
}
