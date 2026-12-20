import { describe, expect, it } from 'vitest';
import { type Access, offerVisible } from './access';

const available: Access = { access: 'available', ends: 0, status: 'checking' };
const trial: Access = { ...available, access: 'trial' };
const expired: Access = { ...available, access: 'expired' };
const paid: Access = { ...available, access: 'owned' };

describe('Google Play TV offer', () => {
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
