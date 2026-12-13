import { errorText } from './errors';
import { episodeKey, library } from './library.svelte';
import type { Episode, Info, MovieItem, SeriesItem } from './models';
import { store } from './store.svelte';
import { metaParts } from './titleInfo';

/** Numbered seasons in order, then the episodes that have none. */
const bySeason = (a: number | null, b: number | null) => (a ?? Infinity) - (b ?? Infinity);

/** A film's own page: what the list said, then what its provider adds. */
export class MoviePage {
  readonly item: MovieItem;
  info = $state.raw<Info | null>(null);
  loading = $state(true);

  constructor(item: MovieItem) {
    this.item = item;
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
  rating = $derived.by(() => this.info?.rating ?? this.item.movie.rating);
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
    store
      .episodes(item)
      .then((list) => {
        this.episodes = list;
        this.season = this.resumeSeason(list) ?? list.map((e) => e.season).sort(bySeason)[0] ?? null;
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
  rating = $derived.by(() => this.info?.rating ?? this.item.series.rating);
  meta = $derived(metaParts(this.info));
  backdrop = $derived(this.info?.backdrop ?? null);
  saved = $derived.by(() => library.myList.has(this.item.id));

  /** The episode to carry on with: the one left unfinished, else the first not watched, else the first. */
  next = $derived.by((): Episode | undefined => {
    const state = (e: Episode) => library.progress[episodeKey(this.item.id, e)];
    const ordered = [...this.episodes].sort((a, b) => bySeason(a.season, b.season) || (a.number ?? 0) - (b.number ?? 0));
    return ordered.find((e) => library.startAt(episodeKey(this.item.id, e)) > 0) ?? ordered.find((e) => !state(e)?.watched) ?? ordered[0];
  });

  private resumeSeason(list: Episode[]): number | null | undefined {
    return list.find((e) => library.startAt(episodeKey(this.item.id, e)) > 0)?.season;
  }

  progress(e: Episode) {
    return library.progress[episodeKey(this.item.id, e)];
  }

  play(e: Episode, fromStart = false) {
    void store.playEpisode(this.item, e, this.episodes, fromStart);
  }

  toggleWatched(e: Episode) {
    const key = episodeKey(this.item.id, e);
    library.setWatched(key, { kind: 'episode', series: this.item.id, episode: e }, !library.progress[key]?.watched);
  }

  markSeason(season: number) {
    for (const e of this.episodes.filter((x) => x.season === season)) {
      library.setWatched(episodeKey(this.item.id, e), { kind: 'episode', series: this.item.id, episode: e }, true);
    }
  }

  toggleSaved() {
    library.toggleHidden(library.myList, this.item.id);
  }
}
