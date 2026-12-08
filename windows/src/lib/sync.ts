// Stream sync, the parts without the app: what names a channel across two copies of the app, and the
// session's status as `sync.rs` sends it.
import { channelKey } from './lineup';
import { epgKey, type LiveItem } from './models';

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

export function streamRef(item: LiveItem): StreamRef {
  return { provider: item.source.provider, channel: item.channel.id, name: item.channel.name, epg: item.channel.epgId };
}

export function sameRef(a: StreamRef | null | undefined, b: StreamRef | null | undefined): boolean {
  return !!a && !!b && a.provider === b.provider && a.channel === b.channel && a.name === b.name && a.epg === b.epg;
}

/**
 * The channel of `items` that plays `ref`: the same channel of the same source type first, then the
 * same guide id, then the same name once prefixes and quality are left out.
 */
export function findChannel(ref: StreamRef, items: LiveItem[]): LiveItem | undefined {
  const epg = ref.epg ? epgKey(ref.epg) : null;
  const name = channelKey(ref.name);
  return (
    items.find((i) => i.source.provider === ref.provider && i.channel.id === ref.channel) ??
    (epg ? items.find((i) => i.channel.epgId && epgKey(i.channel.epgId) === epg) : undefined) ??
    (name ? items.find((i) => channelKey(i.channel.name) === name) : undefined)
  );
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
