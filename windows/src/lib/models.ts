// The JSON shapes of nightglass-core (core/src/models.rs).

export interface Channel {
  id: string;
  name: string;
  number: number | null;
  group: string | null;
  logo: string | null;
  epgId: string | null;
  stream: string;
  headers: Record<string, string>;
  /** Seconds of past programmes the server can replay; null without replay. */
  catchupWindow?: number | null;
  /** Encrypted: greyed out while protected content is off. */
  protected?: boolean;
}

/** What a player opens: `stream_url`, `catchup_url`, `movie_url` and `episode_url` answer with it. */
export interface Playback {
  tracks?: { url: string; language?: string | null; title?: string | null }[];
  /** Media3's manifest type and local license endpoint. Provider credentials stay in Rust. */
  drm?: { manifest: 'dash' | 'hls'; license: string };
  url: string;
  headers: Record<string, string>;
  /** The stream's own address when `url` is the app's relay or joins several tracks. */
  link?: string;
  /** Sorted by start, each with a title. */
  chapters?: Chapter[];
  /** Opened letting its view be passed on, should it be shareable. */
  shared?: boolean;
}

/** What a plugin needs the user to do outside the app: open `url`, enter `code`. Sent instead of an error message. */
export interface Prompt {
  message: string;
  url: string | null;
  code: string | null;
  /** Seconds before asking again, while the prompt is shown. */
  retryIn: number | null;
}

/** `start` in seconds. */
export interface Chapter {
  start: number;
  title: string;
}

export type Genre =
  | 'action' | 'adventure' | 'animation' | 'biography' | 'comedy' | 'crime' | 'documentary' | 'drama' | 'family' | 'fantasy' | 'history'
  | 'horror' | 'music' | 'mystery' | 'reality' | 'romance' | 'scifi' | 'sport' | 'thriller' | 'war' | 'western';

/** What the viewer narrows a list of films or series to. */
export interface TitlePicks {
  genre: Genre | null;
  year: number | null;
  country: string | null;
}

/** What there is to pick from. */
export interface TitleOptions {
  genres: Genre[];
  years: number[];
  countries: string[];
}

export interface Movie {
  imdbId?: string | null;
  year?: number | null;
  added?: number | null;
  genres?: Genre[];
  /** The country or language the provider files it under: "FR". */
  country?: string | null;
  id: string;
  name: string;
  group: string | null;
  poster: string | null;
  stream: string;
  rating: number | null;
  plot: string | null;
  /** Seconds. */
  duration?: number | null;
  /** Unix seconds, for a replay that expires. */
  availableUntil?: number | null;
  /** Encrypted: greyed out while protected content is off. */
  protected?: boolean;
}

export interface Series {
  imdbId?: string | null;
  year?: number | null;
  added?: number | null;
  /** Unix seconds: when it last changed at the provider, such as for a new episode. */
  updated?: number | null;
  genres?: Genre[];
  /** The country or language the provider files it under: "FR". */
  country?: string | null;
  id: string;
  name: string;
  group: string | null;
  poster: string | null;
  rating: number | null;
  plot: string | null;
}

export interface Episode {
  id: string;
  title: string;
  /** Dated broadcasts (news, magazines) have neither season nor number. */
  season: number | null;
  number: number | null;
  stream: string;
  plot: string | null;
  /** Unix seconds. */
  aired?: number | null;
  /** Seconds. */
  duration?: number | null;
  /** A still of this episode; the series' poster stands for the show. */
  thumbnail?: string | null;
  /** Unix seconds, for a replay that expires. */
  availableUntil?: number | null;
  /** Encrypted: greyed out while protected content is off. */
  protected?: boolean;
}

/** Times are Unix seconds. */
export interface Programme {
  artwork?: string | null;
  channel: string;
  start: number;
  end: number;
  title: string;
  desc: string | null;
}

export interface CatalogProgress {
  live: Catalog | null;
  service: string;
  completed: number;
  total: number;
  movies: number;
  series: number;
}

export interface Catalog {
  channels: Channel[];
  movies: Movie[];
  series: Series[];
  epgUrl: string | null;
  account?: Account | null;
  /** Guide entries sent with the catalog, matched to channels by `epgId`. */
  programmes?: Programme[];
  /** On Android the backend keeps the films and series: `movies` and `series` are some of them, and these are the
   * categories with how many titles each has. */
  titles?: Record<'movies' | 'series', TitleGroup[]>;
}

export type TitleGroup = [name: string | null, count: number];

/** What to look for among the titles the backend keeps. */
export interface TitleQuery extends Partial<TitlePicks> {
  text?: string;
  /** The exact name. */
  name?: string;
  group?: string;
  /** Ratings looked up online, by `store.titleKey`. */
  scores?: Record<string, number>;
  order?: 'source' | 'recent' | 'high' | 'low';
  minimum?: number;
  /** Asks for the `TitleOptions` too. */
  options?: boolean;
  offset?: number;
  limit?: number;
}

/** An IPTV subscription as the server describes it (Xtream). Times are Unix seconds. */
export interface Account {
  status: string | null;
  expires: number | null;
  maxConnections: number | null;
  activeConnections: number | null;
  trial: boolean;
  /** The provider's own words ("Welcome to …", an announcement). */
  message?: string | null;
}

export type FieldKind = 'text' | 'secret' | 'url' | 'location' | 'mac';

/** One setting a provider asks for when a source is added. `location` also takes a local file. */
export interface Field {
  key: string;
  label: string;
  kind: FieldKind;
  required: boolean;
  placeholder: string | null;
  default: string | null;
}

export interface Preset {
  label: string;
  name: string;
  config: Record<string, string>;
}

/** A source type: built in (M3U, Xtream, Stalker) or added by a plugin. */
export interface ProviderInfo {
  id: string;
  name: string;
  fields: Field[];
  /** Links are short-lived: `stream_url` is asked at play time. */
  resolvesStreams: boolean;
  presets: Preset[];
}

/** A file of the plugins folder: the provider it added, or why it didn't load. */
export interface PluginStatus {
  update: { version: string } | null;
  file: string;
  /** The `ProviderInfo.id` it adds, once loaded. */
  id: string | null;
  provider: string | null;
  error: string | null;
}

export function sourceCacheKey(source: Source) {
  return source.cacheRevision ? source.id + '-' + source.cacheRevision : source.id;
}

export interface Source {
  id: string;
  cacheRevision?: string;
  name: string;
  /** A `ProviderInfo.id`. */
  provider: string;
  /** Settings keyed by `Field.key`; empty fields are absent. */
  config: Record<string, string>;
  /** Kept, and asked for nothing. */
  disabled?: boolean;
}

/** A channel and the source it came from (Stalker needs the source to resolve its link). */
export interface LiveItem {
  id: string;
  source: Source;
  channel: Channel;
  /** What the player opens, when known up front rather than asked of the source at play time. */
  playback?: Playback;
  /** The feeds of the same channel when duplicates are merged, best first (this item among them). */
  variants?: LiveItem[];
}

/** What the provider says about one film or series, beyond the list. */
export interface Info {
  plot: string | null;
  cast: string | null;
  director: string | null;
  genre: string | null;
  release: string | null;
  duration: string | null;
  rating: number | null;
  /** A YouTube video id or address. */
  trailer: string | null;
  backdrop: string | null;
}

export interface MovieItem {
  id: string;
  source: Source;
  movie: Movie;
}

export interface SeriesItem {
  id: string;
  source: Source;
  series: Series;
}

/** Same rule as `xmltv::epg_key`: iptv-org ids carry a feed suffix (`6ter.fr@SD`) that guides don't. */
export function epgKey(id: string): string {
  return id.split('@')[0].toLowerCase();
}
