// Stream sync, the parts without the app: what names a channel across two copies of the app, and the
// session's status as `sync.rs` sends it.
import type { LiveItem } from './models';
import type { Arrangement } from './tileLayout';

/** A channel as another copy of the app finds it in its own sources. */
export interface StreamRef {
  /** The source type: `m3u`, `xtream`, `stalker` or a plugin's. */
  provider: string;
  /** The channel's id in that source. */
  channel: string;
  name: string;
  epg: string | null;
}

export type SyncState = 'hosting' | 'waiting' | 'following' | 'desynced' | 'outOfReach' | 'ended';
export type SyncReason = 'codeGuessed' | 'unreachable' | 'hostLeft' | 'connectionLost';

/** The main player's view id; multi-view tile `i` is `tile{i}`. */
export const MAIN = 'main';

export const tileId = (index: number) => `tile${index}`;

export function tileIndex(id: string | null | undefined): number | null {
  const m = /^tile([0-3])$/.exec(id ?? '');
  return m ? Number(m[1]) : null;
}

export interface Grid {
  count: 2 | 4;
  arrangement: Arrangement;
}

/** One of this app's players as the sync session hears of it. */
export interface LocalView {
  id: string;
  stream: StreamRef | null;
  /** A follower: the host's view it keeps to, when not the one with its own id. */
  follows: string | null;
}

export interface Shows {
  views: LocalView[];
  main: string | null;
  grid: Grid | null;
}

/** What the host shows: its views in the grid's order, the one with the sound, and its grid. */
export interface Shown {
  views: { id: string; stream: StreamRef | null }[];
  main: string | null;
  grid: Grid | null;
}

export interface SyncStatus {
  role: 'host' | 'follower';
  state: SyncState;
  code: string | null;
  followers: number;
  /** A follower: what the host shows. */
  host: Shown | null;
  reason: SyncReason | null;
}

/** What a host shows, checked: a grid this app cannot lay out is a single picture. */
export function asShown(v: unknown): Shown | null {
  if (!v || typeof v !== 'object') return null;
  const r = v as Record<string, unknown>;
  if (!Array.isArray(r.views)) return null;
  const views = r.views.flatMap((x) => {
    const view = x as Record<string, unknown> | null;
    return view && typeof view.id === 'string' ? [{ id: view.id, stream: asStreamRef(view.stream) }] : [];
  });
  const g = r.grid as Record<string, unknown> | null | undefined;
  const grid: Grid | null =
    g && (g.count === 2 || g.count === 4) ? { count: g.count, arrangement: g.arrangement === 'main' ? 'main' : 'equal' } : null;
  return { views, main: typeof r.main === 'string' ? r.main : null, grid };
}

/** The view a single player keeps to: the one with the sound, or the first. */
export function heardView(shown: Shown): Shown['views'][number] | undefined {
  return shown.views.find((v) => v.id === shown.main) ?? shown.views[0];
}

/** The host's tiles as this app's, in the grid's order: each tile once, at most `count`. */
export function placedTiles(shown: Shown): { index: number; stream: StreamRef | null }[] {
  const placed: { index: number; stream: StreamRef | null }[] = [];
  for (const v of shown.views) {
    const index = tileIndex(v.id);
    if (index !== null && !placed.some((p) => p.index === index)) placed.push({ index, stream: v.stream });
  }
  return placed.slice(0, shown.grid?.count ?? 4);
}

/** A stream from a peer, checked: anything else is no stream. */
export function asStreamRef(v: unknown): StreamRef | null {
  if (!v || typeof v !== 'object') return null;
  const r = v as Record<string, unknown>;
  const text = (x: unknown) => typeof x === 'string';
  return text(r.provider) && text(r.channel) && text(r.name) && (r.epg == null || text(r.epg))
    ? { provider: r.provider as string, channel: r.channel as string, name: r.name as string, epg: (r.epg as string | null | undefined) ?? null }
    : null;
}

export function streamRef(item: LiveItem): StreamRef {
  return { provider: item.source.provider, channel: item.channel.id, name: item.channel.name, epg: item.channel.epgId };
}

/** The same channel of the same source type: the stream the host watches, whatever it is called. */
export function sameRef(a: StreamRef | null | undefined, b: StreamRef | null | undefined): boolean {
  return !!a && !!b && a.provider === b.provider && a.channel === b.channel;
}

/** The channel of `items` that plays `ref`: the same channel of the same source type, nothing else. */
export function findChannel(ref: StreamRef, items: LiveItem[]): LiveItem | undefined {
  return items.find((i) => sameRef(streamRef(i), ref));
}

/** A code as the host reads it out: words separated by spaces or hyphens. */
export function tidyCode(typed: string): string {
  return typed
    .trim()
    .toLowerCase()
    .split(/[\s-]+/)
    .filter(Boolean)
    .join('-');
}
