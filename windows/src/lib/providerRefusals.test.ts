import { describe, expect, it, vi } from 'vitest';
import { refusal, troubleOf } from './errors';
import { failed, held, restored, said, suspended, type Failure } from './providerRefusals';

const HOUR = 3_600_000;
const now = 1_800_000_000_000;
const row = (kind: Failure['kind'], times: number) => {
  let failure: Failure | undefined;
  return Array.from({ length: times }, () => (failure = failed({ kind }, failure, now)).until);
};

describe('when a provider may be asked again', () => {
  it('leaves what waiting does not change to the viewer', () => {
    for (const kind of ['credentials', 'refused', 'inactive'] as const) {
      const failure = failed({ kind }, undefined, now);
      expect(suspended(failure)).toBe(true);
      expect(held(failure, now + 1000 * 24 * HOUR)).toBe(true);
    }
  });

  it('gives up on an address that keeps answering 404, as panels hide a wrong account behind one', () => {
    expect(row('missing', 3)).toEqual([now + HOUR, now + 2 * HOUR, null]);
  });

  it('follows the wait a busy server asks for, an hour without one', () => {
    const until = (retryAfter?: number) => failed({ kind: 'busy', status: 429, retryAfter }, undefined, now).until;
    expect([until(), until(0), until(5), until(7_200)]).toEqual([now + HOUR, now + HOUR, now + 60_000, now + 2 * HOUR]);
  });

  it('waits twice as long after each failure in a row, within bounds', () => {
    const random = vi.spyOn(Math, 'random').mockReturnValue(0.5);
    try {
      expect(row('server', 8).map((until) => (until! - now) / 60_000)).toEqual([10, 20, 40, 80, 160, 320, 360, 360]);
      expect(row('network', 6).map((until) => (until! - now) / 60_000)).toEqual([5, 10, 20, 40, 60, 60]);
    } finally {
      random.mockRestore();
    }
  });

  it('is not held up by a clock set back', () => {
    const failure = failed({ kind: 'busy' }, undefined, now);
    expect([held(failure, now), held(failure, now - 1), held(failure, now + HOUR), held(undefined)]).toEqual([true, false, false, false]);
  });

  it('gives up on a missing address after three such answers, not after other failures', () => {
    let failure = failed({ kind: 'server', status: 502 }, failed({ kind: 'network' }, undefined, now), now);
    const waits = [1, 2, 3].map(() => (failure = failed({ kind: 'missing', status: 404 }, failure, now)).until);
    expect(waits).toEqual([now + HOUR, now + 2 * HOUR, null]);
  });

  it('keeps answers between launches, not a server out of reach, and reads what 0.31 kept', () => {
    const kept = { a: failed({ kind: 'missing', status: 404 }, undefined, now), b: failed({ kind: 'network' }, undefined, now), c: { status: 403, at: now }, d: { status: 429, at: now }, e: null };
    const back = restored(JSON.parse(JSON.stringify(kept)));
    expect(Object.keys(back)).toEqual(['a', 'c', 'd']);
    expect(back.a).toEqual(kept.a);
    expect([back.c.until, back.d.until]).toEqual([null, now + HOUR]);
    expect(restored(null)).toEqual({});
    expect([back.a, { ...back.a, status: null, kind: 'inactive' as const }].map(said)).toEqual(['The server answered 404.', 'The account is not active.']);
  });
});

describe('what an error says about a provider', () => {
  it.each([
    [{ message: 'x', provider: { kind: 'inactive' } }, 'inactive', true],
    ['loading failed (HTTP 403)', 'refused', true],
    ['ERROR_CODE_IO_BAD_HTTP_STATUS: Response code: 404', 'missing', false],
    ['The server answered 509.', 'busy', true],
    ['The server refused the credentials.', 'credentials', true],
    ['loading failed', undefined, false],
    [null, undefined, false],
  ])('%j', (raw, kind, turnedAway) => {
    expect(troubleOf(raw)?.kind).toBe(kind);
    expect(refusal(raw)).toBe(turnedAway);
  });
});
