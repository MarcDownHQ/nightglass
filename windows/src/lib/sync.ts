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
  /** A follower: it plays the host's view through the host, which passes it on. */
  restream: boolean;
}

export interface Shows {
  views: LocalView[];
  main: string | null;
  grid: Grid | null;
  /** A follower: the host's views it cannot open itself. */
  missing: string[];
}

/** What the host shows: its views in the grid's order, the one with the sound, and its grid. */
export interface Shown {
  views: { id: string; stream: StreamRef | null }[];
  main: string | null;
  grid: Grid | null;
}

/** What a host passes on to one follower. */
export interface Upload {
  /** Counts the followers in the order they joined, from 1. */
  follower: number;
  views: string[];
  /** Bytes per second. */
  rate: number;
}

export interface SyncStatus {
  role: 'host' | 'follower';
  state: SyncState;
  code: string | null;
  followers: number;
  /** A host: the followers it passes views on to. */
  uploads: Upload[];
  /** A follower: what the host shows. */
  host: Shown | null;
  /** A follower: the host's views it passes on to this one. */
  restreamed: string[];
  reason: SyncReason | null;
}

/** A status as sent: with the number this page gave its session. */
export type SentStatus = SyncStatus & { session: number };

/** The uploads as sent, checked. */
export function asUploads(v: unknown): Upload[] {
  if (!Array.isArray(v)) return [];
  return v.flatMap((x) => {
    const u = x as Record<string, unknown> | null;
    return u && typeof u.follower === 'number' && typeof u.rate === 'number' && Array.isArray(u.views)
      ? [{ follower: u.follower, rate: u.rate, views: u.views.filter((w): w is string => typeof w === 'string') }]
      : [];
  });
}

export function asViews(v: unknown): string[] {
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
}

/** The source type of a channel the host passes on: none of this app's sources. */
export const VIA_HOST = 'via-host';

/** The host's `view`, playing `ref`, as this app plays it through the host at `url`. */
export function viaHost(view: string, ref: StreamRef, url: string, label: string): LiveItem {
  return {
    id: viaHostId(view, ref),
    source: { id: VIA_HOST, name: label, provider: VIA_HOST, config: {} },
    channel: { id: view, name: ref.name, number: null, group: label, logo: null, epgId: ref.epg, stream: url, headers: {} },
    playback: { url, headers: {} },
  };
}

function viaHostId(view: string, ref: StreamRef): string {
  return `${VIA_HOST}:${view}:${ref.provider}:${ref.channel}`;
}

/** Whether the host still passes on `item`, which only plays through it: a follower's view that shows that channel. */
export function passesOn(status: SyncStatus | null, item: LiveItem): boolean {
  if (status?.role !== 'follower' || status.state === 'ended') return false;
  const view = item.channel.id;
  const stream = status.host?.views.find((v) => v.id === view)?.stream;
  return !!stream && status.restreamed.includes(view) && viaHostId(view, stream) === item.id;
}

/** How this app opens one of the host's views: its own channel, through the host, or not at all. */
export type Via = 'own' | 'host' | 'none';

/** One of the host's views as this app opens it. */
export interface Placed {
  view: string;
  stream: StreamRef | null;
  item: LiveItem | null;
  via: Via;
}

/** The host's `view` playing `stream`: this app's own channel `own` first, else `passed`, the host's feed of it. */
export function place(view: string, stream: StreamRef | null, own: LiveItem | null | undefined, passed: LiveItem | null): Placed {
  if (own) return { view, stream, item: own, via: 'own' };
  if (passed) return { view, stream, item: passed, via: 'host' };
  return { view, stream, item: null, via: 'none' };
}

/** The host's views this app cannot open itself: the host may pass them on. */
export function missingViews(placed: Placed[]): string[] {
  return placed.flatMap((p) => (p.stream && p.via !== 'own' ? [p.view] : []));
}

/** The channels of `placed` that play `via`, for people. */
export function namesVia(placed: Placed[], via: Via, name: (stream: StreamRef) => string): string[] {
  return placed.flatMap((p) => (p.stream && p.via === via ? [name(p.stream)] : []));
}

export function isViaHost(item: LiveItem | null | undefined): boolean {
  return item?.source.provider === VIA_HOST;
}

/** A live channel opened while its view could not be passed on, that opens again once it can: not one played through
 * the host, nor a protected one. */
export function opensAgainToShare(item: LiveItem | null | undefined, shared: boolean | null | undefined, decoded: boolean): boolean {
  return !!item && shared === false && !decoded && !item.playback && !isViaHost(item) && !item.channel.protected;
}

/** The tiles of `shown` that open again to be passed on. */
export function tilesToShare(tiles: { item: LiveItem | null; shared: boolean | null; decoded: number | null }[], shown: number[]): number[] {
  return shown.filter((i) => opensAgainToShare(tiles[i].item, tiles[i].shared, tiles[i].decoded !== null));
}

/** An upload rate, for people: megabits per second. */
export function rateText(bytesPerSecond: number): string {
  return `${((bytesPerSecond * 8) / 1_000_000).toFixed(1)} Mb/s`;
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
