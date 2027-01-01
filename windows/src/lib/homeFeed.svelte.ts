import { t } from './i18n.svelte';
import { episodeLine, library } from './library.svelte';
import type { LiveItem, MovieItem, Programme, SeriesItem } from './models';
import { store } from './store.svelte';
import { dateLabel, duration } from './theme';

/** A film or an episode left unfinished, as a Home screen shows it. */
export interface Continuing {
  id: string;
  title: string;
  subtitle: string;
  poster: string | null;
  progress: number;
  play: () => void;
  /** The film, or the series of the episode. */
  movie?: MovieItem;
  series?: SeriesItem;
}

/** What a Home screen opens on: the last channel, what was left half-watched, the favourites, the recent ones, what is coming. */
export class HomeFeed {
  private byId = $derived(new Map(store.lineup.flatMap((row) => [row, ...(row.variants ?? [])].map((c) => [c.id, row] as const))));
  private movies = $derived(new Map(store.movies.map((m) => [m.id, m])));
  private shows = $derived(new Map(store.series.map((s) => [s.id, s])));

  recent = $derived([...new Set(library.recents.flatMap((id) => this.byId.get(id) ?? []))]);
  last = $derived<LiveItem | undefined>(this.recent[0]);
  firstList = $derived(library.favoriteLists[0]);
  favorites = $derived([...new Set((this.firstList?.items ?? []).flatMap((id) => this.byId.get(id) ?? []))]);

  /** Everything left unfinished, the latest first. */
  started = $derived.by(() => {
    const out: Continuing[] = [];
    for (const [id, p] of library.continuing) {
      const r = p.resume;
      const progress = p.position / p.duration;
      if (r.kind === 'movie') {
        const movie = this.movies.get(id);
        if (!movie) continue;
        const subtitle = t('{time} left', { time: duration(p.duration - p.position) });
        out.push({ id, title: movie.movie.name, subtitle, poster: movie.movie.poster, progress, play: () => void store.playMovie(movie), movie });
      } else {
        const series = this.shows.get(r.series);
        if (!series) continue;
        const subtitle = episodeLine(r.episode);
        out.push({
          id,
          title: series.series.name,
          subtitle,
          poster: series.series.poster,
          progress,
          play: () => void store.playEpisode(series, r.episode),
          series,
        });
      }
    }
    return out;
  });
  continuing = $derived(this.started.slice(0, 12));

  /** Films and series kept in My list, films first. */
  saved = $derived<(MovieItem | SeriesItem)[]>([
    ...store.movies.filter((m) => library.myList.has(m.id)),
    ...store.series.filter((s) => library.myList.has(s.id)),
  ]);

  // The guide can have tens of thousands of channels. Start with the viewer's
  // own lists, then fill the first screen from the start of the visible lineup.
  personal = $derived([...new Set([...this.favorites, ...this.recent, ...store.lineup.slice(0, 200)])].slice(0, 400));

  starting = $derived(
    this.personal
      .flatMap((item) => {
        const p = store.nowNext(item.channel).next;
        return p && p.start > store.now && p.start <= store.now + 1800 ? [{ item, p }] : [];
      })
      .sort((a, b) => a.p.start - b.p.start)
      .slice(0, 12),
  );

  missed = $derived(
    [...new Set([...this.favorites, ...this.recent])]
      .slice(0, 100)
      .flatMap((item) => {
        const window = item.channel.catchupWindow;
        if (!window) return [];
        const programmes = store.programmes(item.channel);
        for (let i = programmes.length - 1; i >= 0; i--) {
          const p = programmes[i];
          if (p.start <= store.now - window) break;
          if (p.end <= store.now && store.canReplay(item, p)) return [{ item, p }];
        }
        return [];
      })
      .sort((a, b) => b.p.end - a.p.end)
      .slice(0, 12),
  );

  added = $derived.by(() => {
    const date = (i: MovieItem | SeriesItem) => ('movie' in i ? i.movie : i.series).added ?? 0;
    return [...store.movies, ...store.series]
      .filter((i) => date(i) > 0)
      .sort((a, b) => date(b) - date(a))
      .slice(0, 12);
  });

  /** Channels with a programme on, in the order of the lineup: looked for among its first ones only. */
  onNow = $derived.by(() => {
    const out: { item: LiveItem; now: Programme }[] = [];
    for (const item of this.personal) {
      const now = store.nowNext(item.channel).now;
      if (now) out.push({ item, now });
      if (out.length === 12) break;
    }
    return out;
  });

  upcoming = $derived(library.reminders.filter((r) => r.end > store.now && this.byId.has(r.channel)).slice(0, 6));

  greeting = $derived.by(() => {
    const h = new Date(store.now * 1000).getHours();
    return h >= 5 && h < 18 ? t('Hello') : t('Good evening');
  });

  today = $derived(dateLabel(store.now, { weekday: 'long', day: 'numeric', month: 'long' }));
}
