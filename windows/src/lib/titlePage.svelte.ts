import { bySeason, inOrder } from './episodeOrder';
import { ratings } from './ratings.svelte';
import { errorText } from './errors';
import { episodeKey, library } from './library.svelte';
import type { Episode, Info, MovieItem, SeriesItem } from './models';
import { store } from './store.svelte';
import { metaParts } from './titleInfo';

/** The episode being watched, else the one after the last watched, else the first not watched. */
export function nextEpisode(item: SeriesItem, episodes: Episode[]): Episode | undefined {
  const ordered = inOrder(episodes);
  const seen = (e: Episode) => library.progress[episodeKey(item.id, e)];
  let last = -1;
  let latest = 0;
  let resumed: Episode | undefined;
  ordered.forEach((e, i) => {
    const p = seen(e);
    if (p?.watched && p.updated >= latest) [last, latest] = [i, p.updated];
    if (library.startAt(episodeKey(item.id, e)) > 0 && p.updated > (resumed ? seen(resumed).updated : 0)) resumed = e;
  });
  return (
    resumed ??
    [...ordered.slice(last + 1), ...ordered].find((e) => !seen(e)?.watched) ??
    ordered[0]
  );
}

/** A film's own page: what the list said, then what its provider adds. */
export class MoviePage {
  readonly item: MovieItem;
  info = $state.raw<Info | null>(null);
  loading = $state(true);

  constructor(item: MovieItem) {
    this.item = item;
    void ratings.load(item.movie);
    store
      .movieInfo(item)
      .then((i) => (this.info = i))
      .catch((e) => console.warn(`movie info ${item.movie.name}: ${e}`))
      .finally(() => (this.loading = false));
  }

  started = $derived.by(() => library.startAt(this.item.id) > 0);
  saved = $derived.by(() => library.myList.has(this.item.id));
  watched = $derived.by(() => !!library.progress[this.item.id]?.watched);
  plot = $derived.by(() => this.info?.plot ?? this.item.movie.plot);
  rating = $derived.by(() => ratings.value(this.item.movie, this.info?.rating));
  meta = $derived(metaParts(this.info));
  backdrop = $derived(this.info?.backdrop ?? null);

  toggleSaved() {
    library.toggleHidden(library.myList, this.item.id);
  }
}

/** A series' own page: its seasons and episodes, and what its provider says about it. */
export class SeriesPage {
  readonly item: SeriesItem;
  episodes = $state.raw<Episode[]>([]);
  season = $state<number | null>(null);
  loading = $state(true);
  error = $state<string | null>(null);
  info = $state.raw<Info | null>(null);

  constructor(item: SeriesItem) {
    this.item = item;
    void ratings.load(item.series);
    store
      .episodes(item)
      .then((list) => {
        this.episodes = list;
        this.season = this.next?.season ?? null;
      })
      .catch((e) => (this.error = errorText(e)))
      .finally(() => (this.loading = false));
    store
      .seriesInfo(item)
      .then((i) => (this.info = i))
      .catch((e) => console.warn(`series info ${item.series.name}: ${e}`));
  }

  seasons = $derived([...new Set(this.episodes.map((e) => e.season))].sort(bySeason));
  list = $derived(this.episodes.filter((e) => e.season === this.season));
  plot = $derived.by(() => this.info?.plot ?? this.item.series.plot);
  rating = $derived.by(() => ratings.value(this.item.series, this.info?.rating));
  meta = $derived(metaParts(this.info));
  backdrop = $derived(this.info?.backdrop ?? null);
  saved = $derived.by(() => library.myList.has(this.item.id));

  next = $derived.by((): Episode | undefined => nextEpisode(this.item, this.episodes));

  progress(e: Episode) {
    return library.progress[episodeKey(this.item.id, e)];
  }

  play(e: Episode, fromStart = false) {
    void store.playEpisode(this.item, e, fromStart);
  }

  toggleWatched(e: Episode) {
    const key = episodeKey(this.item.id, e);
    library.setWatched(key, { kind: 'episode', series: this.item.id, episode: e }, !library.progress[key]?.watched);
  }

  markSeason(season: number) {
    library.markEpisodes(this.item.id, this.episodes.filter((e) => e.season === season));
  }

  toggleSaved() {
    library.toggleHidden(library.myList, this.item.id);
  }
}
