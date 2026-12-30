import type { Trouble } from './errors';

/** What a source or its guide last failed with, and when the app may ask for it again by itself. */
export interface Failure {
  kind: Trouble['kind'];
  status: number | null;
  /** Unix ms. */
  at: number;
  /** Failures in a row, of any kind; for a missing address, of that kind. */
  count: number;
  /** Unix ms; null until the viewer asks. */
  until: number | null;
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** Doubles at each failure in a row, give or take a fifth: sources that failed together do not come back together. */
const backoff = (first: number, count: number, most: number) => Math.min(most, first * 2 ** (count - 1)) * (0.8 + Math.random() * 0.4);

function pause({ kind, retryAfter }: Trouble, count: number): number | null {
  const asked = (retryAfter ?? 0) * 1000;
  switch (kind) {
    case 'credentials':
    case 'refused':
    case 'inactive':
      return null;
    // A panel can hide a wrong account behind a 404, and a server being moved answers one too.
    case 'missing':
      return count >= 3 ? null : count * HOUR;
    case 'busy':
      return retryAfter ? Math.max(asked, MINUTE) : HOUR;
    case 'server':
      return Math.max(asked, backoff(10 * MINUTE, count, 6 * HOUR));
    case 'network':
      return backoff(5 * MINUTE, count, HOUR);
  }
}

export function failed(trouble: Trouble, before: Failure | undefined, now = Date.now()): Failure {
  // An address that answers nothing is given up after three such answers, whatever came before.
  const count = trouble.kind === 'missing' && before?.kind !== 'missing' ? 1 : (before?.count ?? 0) + 1;
  const wait = pause(trouble, count);
  return { kind: trouble.kind, status: trouble.status ?? null, at: now, count, until: wait === null ? null : now + wait };
}

/** Whether the app leaves the source alone. A clock set back does not hold it for longer than it was meant to. */
export function held(failure: Failure | undefined, now = Date.now()): boolean {
  return !!failure && (failure.until === null || (now >= failure.at && now < failure.until));
}

/** Whether the viewer has to act: waiting changes nothing. */
export const suspended = (failure: Failure | undefined) => failure?.until === null;

/** What was kept at the last launch. A server that was out of reach may be back: only what it answered counts. */
export function restored(kept: unknown): Record<string, Failure> {
  if (typeof kept !== 'object' || kept === null) return {};
  const failures: Record<string, Failure> = {};
  for (const [id, f] of Object.entries(kept as Record<string, Partial<Failure>>)) {
    if (typeof f?.at !== 'number') continue;
    if (f.kind) {
      if (f.kind !== 'network') failures[id] = { kind: f.kind, status: f.status ?? null, at: f.at, count: f.count ?? 1, until: f.until ?? null };
    } else if (f.status) {
      // Kept by 0.31: a status and its time.
      const last = f.status === 401 || f.status === 403;
      failures[id] = { kind: last ? 'refused' : 'busy', status: f.status, at: f.at, count: 1, until: last ? null : f.at + HOUR };
    }
  }
  return failures;
}

/** The error of a failure kept from an earlier launch, as the backend words it. */
export function said({ kind, status }: Failure): string {
  if (status) return `The server answered ${status}.`;
  if (kind === 'credentials') return 'The server refused the credentials.';
  if (kind === 'inactive') return 'The account is not active.';
  return kind === 'network' ? 'Connection failed.' : 'Unexpected answer.';
}
