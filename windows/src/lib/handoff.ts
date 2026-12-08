// Handoff between one's own devices, the parts without the app: what a snapshot of what plays holds,
// and how another copy of the app finds it in its own sources. The link runs in Rust (`handoff.rs`).
import { fold } from './lineup';
import type { Episode, LiveItem, MovieItem, SeriesItem } from './models';
import { findChannel, streamRef, type StreamRef } from './sync';

/** A film or an episode as another copy of the app finds it in its own sources. */
export interface MovieRef {
  provider: string;
  id: string;
  name: string;
}

export interface EpisodeRef {
  provider: string;
  series: { id: string; name: string };
  episode: { id: string; title: string; season: number | null; number: number | null };
}

export type Main =
  | { kind: 'live'; channel: StreamRef }
  | ({ kind: 'movie' } & MovieRef & Position)
  | ({ kind: 'episode' } & EpisodeRef & Position);

interface Position {
  /** Seconds into the film, at `at`. */
  time: number;
  paused: boolean;
}

/** What plays on a device, as it tells the others. */
export interface Snapshot {
  v: 1;
  /** What the banner says: the channel, film or episode. */
  title: string;
  /** Unix ms when `time` was read, on the device that sent it. */
  at: number;
  main?: Main;
  multiview?: { layout: 2 | 4; arrangement: string; active: number; tiles: (StreamRef | null)[] };
}

/** What the player plays, beyond its stream: the film or the episode, for another device to find. */
export type Vod = { kind: 'movie'; item: MovieItem } | { kind: 'episode'; item: SeriesItem; episode: Episode };

export interface Playing {
  title: string;
  live?: LiveItem;
  vod?: Vod;
  time: number;
  paused: boolean;
}

export interface Tiles {
  layout: 2 | 4;
  arrangement: string;
  active: number;
  items: (LiveItem | null)[];
}

/** The snapshot of what plays, null for nothing. Multi-view wins over the main player, which it stops. */
export function snapshot(playing: Playing | null, tiles: Tiles | null, now: number): Snapshot | null {
  if (tiles && tiles.items.some(Boolean)) {
    const shown = tiles.items.slice(0, tiles.layout);
    const heard = shown[tiles.active] ?? shown.find(Boolean)!;
    return {
      v: 1,
      title: heard.channel.name,
      at: now,
      multiview: { layout: tiles.layout, arrangement: tiles.arrangement, active: tiles.active, tiles: shown.map((i) => (i ? streamRef(i) : null)) },
    };
  }
  if (!playing) return null;
  const base = { v: 1 as const, title: playing.title, at: now };
  if (playing.live) return { ...base, main: { kind: 'live', channel: streamRef(playing.live) } };
  const position = { time: playing.time, paused: playing.paused };
  if (playing.vod?.kind === 'movie') {
    const { source, movie } = playing.vod.item;
    return { ...base, main: { kind: 'movie', provider: source.provider, id: movie.id, name: movie.name, ...position } };
  }
  if (playing.vod?.kind === 'episode') {
    const { item, episode: e } = playing.vod;
    return {
      ...base,
      main: {
        kind: 'episode',
        provider: item.source.provider,
        series: { id: item.series.id, name: item.series.name },
        episode: { id: e.id, title: e.title, season: e.season, number: e.number },
        ...position,
      },
    };
  }
  // A replay or a file the app can't name to another device.
  return null;
}

/** Where a film the other device plays is now: its position, plus the time since, unless paused. */
export function positionNow(main: Position, at: number, now: number): number {
  if (main.paused) return main.time;
  // A clock far off between the devices should not skip the film: at most ten minutes on.
  const since = Math.min(Math.max(0, now - at), 600_000);
  return main.time + since / 1000;
}

/** The film of `movies` that `ref` names: the same id of the same source type, then the same name. */
export function findMovie(ref: MovieRef, movies: MovieItem[]): MovieItem | undefined {
  const name = fold(ref.name);
  return movies.find((m) => m.source.provider === ref.provider && m.movie.id === ref.id) ?? movies.find((m) => fold(m.movie.name) === name);
}

export function findSeries(ref: EpisodeRef['series'] & { provider: string }, series: SeriesItem[]): SeriesItem | undefined {
  const name = fold(ref.name);
  return series.find((s) => s.source.provider === ref.provider && s.series.id === ref.id) ?? series.find((s) => fold(s.series.name) === name);
}

/** The episode of `episodes` that `ref` names: the same id, then the same season and number, then the same title. */
export function findEpisode(ref: EpisodeRef['episode'], episodes: Episode[]): Episode | undefined {
  const title = fold(ref.title);
  return (
    episodes.find((e) => e.id === ref.id) ??
    (ref.number !== null ? episodes.find((e) => e.season === ref.season && e.number === ref.number) : undefined) ??
    episodes.find((e) => fold(e.title) === title)
  );
}

/** The tiles' channels found in `items`; null for an empty tile or one not in these sources. */
export function findTiles(refs: (StreamRef | null)[], items: LiveItem[]): (LiveItem | null)[] {
  return refs.map((ref) => (ref ? (findChannel(ref, items) ?? null) : null));
}

/** Whether `value` looks like a snapshot this version reads. */
export function isSnapshot(value: unknown): value is Snapshot {
  const s = value as Snapshot | null;
  return !!s && typeof s === 'object' && s.v === 1 && typeof s.title === 'string' && typeof s.at === 'number';
}
