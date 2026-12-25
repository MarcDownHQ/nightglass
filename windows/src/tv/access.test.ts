import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type Access, fromStore, offerVisible, RestoreChecks, trialEnd } from './access';

const available: Access = { access: 'available', ends: 0, status: 'checking' };
const trial: Access = { ...available, access: 'trial' };
const expired: Access = { ...available, access: 'expired' };
const paid: Access = { ...available, access: 'owned' };

describe('Google Play TV offer', () => {
  it('keeps the price and Buy button when only the licence service fails', () => {
    expect(fromStore({ ...expired, status: 'error', store: 'ready' }).status).toBe('ready');
    expect(fromStore({ ...expired, status: 'ready', store: 'pending' }).status).toBe('pending');
    expect(fromStore({ ...expired, status: 'error', store: null }).status).toBe('error');
  });

  it('explains the trial on first launch without reopening on every price update', () => {
    expect(offerVisible(available, undefined, false)).toBe(true);
    expect(offerVisible({ ...available, price: '4,99 €', status: 'ready' }, available, false)).toBe(false);
    expect(offerVisible(trial, available, true)).toBe(false);
    expect(offerVisible(trial, undefined, false)).toBe(false);
  });

  it('offers the unlock at expiry and on revocation, with Back available while payment is pending', () => {
    expect(offerVisible(expired, trial, false)).toBe(true);
    expect(offerVisible(expired, paid, false)).toBe(true);
    expect(offerVisible({ ...expired, status: 'pending' }, expired, true)).toBe(true);
    expect(offerVisible({ ...expired, status: 'pending' }, expired, false)).toBe(false);
  });

  it('closes on a restored purchase and lets owners inspect Settings', () => {
    expect(offerVisible(paid, expired, true)).toBe(false);
    expect(offerVisible(paid, undefined, false)).toBe(false);
    expect(offerVisible(paid, undefined, true)).toBe(true);
    expect(offerVisible(trial, undefined, true)).toBe(true);
    expect(offerVisible(paid, paid, true)).toBe(true);
    expect(offerVisible(trial, trial, true)).toBe(true);
  });
});

describe('restoring a delayed Play unlock', () => {
  const empty: Access = { ...expired, status: 'ready', price: '€4.99' };

  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  it('only retries an explicit restore, waiting for each response and stopping on ownership', () => {
    const query = vi.fn();
    const checks = new RestoreChecks(query, vi.fn());
    expect(checks.observe(empty)).toBe('idle');
    checks.start();
    expect(query).toHaveBeenCalledTimes(1);
    expect(checks.observe(expired)).toBe('checking');
    vi.advanceTimersByTime(10000);
    expect(query).toHaveBeenCalledTimes(1);
    expect(checks.observe(empty)).toBe('waiting');
    vi.advanceTimersByTime(2000);
    checks.observe(empty);
    vi.advanceTimersByTime(1000);
    expect(query).toHaveBeenCalledTimes(2);
    checks.observe(empty);
    vi.advanceTimersByTime(7000);
    expect(query).toHaveBeenCalledTimes(3);
    checks.observe(empty);
    expect(checks.observe({ ...paid, status: 'ready' })).toBe('idle');
    vi.runAllTimers();
    expect(query).toHaveBeenCalledTimes(3);
  });

  it.each(['pending', 'buying', 'error'] as const)('cancels retries on %s', (status) => {
    const query = vi.fn();
    const checks = new RestoreChecks(query, vi.fn());
    checks.start();
    checks.observe(empty);
    expect(checks.observe({ ...empty, status })).toBe('idle');
    expect(checks.observe(empty)).toBe('idle');
    vi.runAllTimers();
    expect(query).toHaveBeenCalledTimes(1);
  });

  it('bounds retries even without a price and allows a new restore after dismissal', () => {
    const query = vi.fn();
    const checks = new RestoreChecks(query, vi.fn());
    checks.start();
    for (let i = 0; i < 9; i++) {
      expect(checks.observe({ ...available, status: 'unavailable' })).toBe('waiting');
      vi.advanceTimersToNextTimer();
    }
    expect(checks.observe(empty)).toBe('finished');
    expect(checks.observe(available)).toBe('idle');
    expect(vi.getTimerCount()).toBe(0);
    vi.runAllTimers();
    expect(query).toHaveBeenCalledTimes(10);
    checks.start();
    expect(checks.observe(empty)).toBe('waiting');
    checks.stop();
    expect(checks.observe(empty)).toBe('idle');
    vi.runAllTimers();
    expect(query).toHaveBeenCalledTimes(11);
  });

  it('reads status once after a lost callback and times out without a second purchase query', () => {
    const query = vi.fn();
    const timeout = vi.fn();
    const checks = new RestoreChecks(query, timeout);
    checks.start();
    expect(checks.observe(expired)).toBe('checking');
    vi.advanceTimersByTime(15000);
    expect(query.mock.calls).toEqual([['restore'], ['status']]);
    expect(checks.observe(expired)).toBe('checking');
    vi.advanceTimersByTime(15000);
    expect(timeout).toHaveBeenCalledOnce();
    expect(checks.observe(empty)).toBe('idle');
    vi.runAllTimers();
    expect(query).toHaveBeenCalledTimes(2);
  });

  it('cancels the status timeout on recovery and dismissal', () => {
    const query = vi.fn();
    const timeout = vi.fn();
    const checks = new RestoreChecks(query, timeout);
    checks.start();
    vi.advanceTimersByTime(15000);
    expect(checks.observe(paid)).toBe('idle');
    checks.start();
    checks.stop();
    vi.runAllTimers();
    expect(query.mock.calls).toEqual([['restore'], ['status'], ['restore']]);
    expect(timeout).not.toHaveBeenCalled();
  });

  it('formats the supplied local expiry, including the time, in both languages', () => {
    const end = new Date(2026, 11, 27, 15, 42).getTime();
    expect(trialEnd(end, 'en-US')).toMatch(/Dec 27, 2026.*3:42/);
    expect(trialEnd(end, 'fr-FR')).toMatch(/27 déc.*2026.*15:42/);
  });
});
