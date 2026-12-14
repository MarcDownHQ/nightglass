import type { Episode, LiveItem, MovieItem, Programme, SeriesItem, Source } from './models';

export type Media =
  | { kind: 'live'; item: LiveItem }
  | { kind: 'replay'; item: LiveItem; programme: Programme }
  | { kind: 'movie'; item: MovieItem }
  | { kind: 'episode'; item: SeriesItem; episode: Episode };

/** No stream addresses, headers, source config or local database IDs on the wire.
 * Even a channel ID can contain an IPTV password. Compare digests locally. */
export interface Offer {
  token: string;
  kind: Media['kind'];
  provider: string;
  digest: string;
  name: string;
  episode?: string;
  start?: number;
  duration?: number;
  position: number;
  requested: boolean;
}

export async function fingerprint(source: Source, ...ids: string[]) {
  // Numeric stream IDs are scoped to a portal. Never match another server by number.
  const server = source.provider === 'xtream' ? source.config.server : source.provider === 'stalker' ? source.config.portal : '';
  const input = JSON.stringify([source.provider, server?.trim().replace(/\/+$/, ''), ...ids]);
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(input));
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

function safeLabel(label: string) {
  return !label.includes('://') && !/[\x00-\x1f]/.test(label) && label.length < 300;
}

export async function describe(media: Media): Promise<Offer | null> {
  const source = media.item.source;
  const entry = media.kind === 'movie' ? media.item.movie : media.kind === 'episode' ? media.item.series : media.item.channel;
  if (!safeLabel(entry.name) || !safeLabel(source.provider)) return null;
  // Untitled M3U entries fall back to a possibly secret URL path component.
  if (source.provider === 'm3u' && entry.id.split(/[?#]/, 1)[0].split('/').at(-1) === entry.name) return null;
  const digest = await fingerprint(source, entry.id);
  const base = { token: crypto.randomUUID(), kind: media.kind, provider: source.provider, name: entry.name, digest, position: 0, requested: false };
  if (media.kind === 'episode') return { ...base, episode: await fingerprint(source, entry.id, media.episode.id) };
  if (media.kind === 'replay') return { ...base, start: media.programme.start };
  return base;
}

export function validOffer(v: unknown): v is Offer {
  if (!v || typeof v !== 'object') return false;
  const o = v as Offer;
  return (
    ['live', 'replay', 'movie', 'episode'].includes(o.kind) &&
    typeof o.token === 'string' &&
    o.token.length === 36 &&
    typeof o.provider === 'string' &&
    safeLabel(o.provider) &&
    typeof o.name === 'string' &&
    safeLabel(o.name) &&
    typeof o.digest === 'string' &&
    /^[a-f0-9]{64}$/.test(o.digest) &&
    (o.kind !== 'episode' || (typeof o.episode === 'string' && /^[a-f0-9]{64}$/.test(o.episode))) &&
    (o.kind !== 'replay' || Number.isSafeInteger(o.start)) &&
    (o.duration === undefined || validTime(o.duration)) &&
    validTime(o.position) &&
    typeof o.requested === 'boolean'
  );
}

export function validTime(v: unknown): v is number {
  return typeof v === 'number' && Number.isFinite(v) && v >= 0 && v < 864000;
}

/** Never guess between two providers' channels, or two subscriptions with the same catalogue. */
export async function match<T extends { source: Source }>(offer: Offer, rows: T[], entry: (row: T) => { id: string; name: string }) {
  const candidates = rows.filter((r) => r.source.provider === offer.provider && entry(r).name === offer.name);
  const matches = [];
  for (const row of candidates) if ((await fingerprint(row.source, entry(row).id)) === offer.digest) matches.push(row);
  return matches.length === 1 ? matches[0] : null;
}

/** At most one receiver can claim a playback. A new play always needs a new offer.
 * No positive reply is produced until the native stop has succeeded. */
export class Sender {
  token: string | null = null;
  async release(token: string, stop: () => Promise<void>) {
    if (!token || token !== this.token) return false;
    this.token = null;
    await stop();
    return true;
  }
}

export interface Ticket {
  session: string;
  token: string;
  request: string;
}

export class Receiver {
  pending: Ticket | null = null;
  matches(reply: Ticket) {
    const p = this.pending;
    return !!p && p.session === reply.session && p.token === reply.token && p.request === reply.request;
  }

  consume(reply: Ticket) {
    if (!this.matches(reply)) return false;
    this.pending = null;
    return true;
  }
}
