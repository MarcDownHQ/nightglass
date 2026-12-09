// Stream sync, the parts without the app: what names a channel across two copies of the app, and the
// session's status as `sync.rs` sends it.
import type { LiveItem } from './models';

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

export interface SyncStatus {
  role: 'host' | 'follower';
  state: SyncState;
  code: string | null;
  followers: number;
  /** A follower: the channel the host plays. */
  stream: StreamRef | null;
  reason: SyncReason | null;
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
