import { afterEach, expect, it, vi } from 'vitest';
import { library } from './library.svelte';
import { removePin, toggleCategoryLock, unlock } from './parental';

const { ask, notify } = vi.hoisted(() => ({ ask: vi.fn(), notify: vi.fn() }));
vi.mock('./dialogs.svelte', () => ({ prompt: { ask } }));
vi.mock('./player.svelte', () => ({ player: { notify } }));

afterEach(async () => {
  library.unlocked = false;
  library.lockedGroups.clear();
  await library.setPin(null);
  vi.resetAllMocks();
  vi.restoreAllMocks();
});

it('leaves the category alone after cancellation or mismatched confirmation', async () => {
  ask.mockResolvedValueOnce(null).mockResolvedValueOnce('0123').mockResolvedValueOnce('123');
  await toggleCategoryLock('live');
  await toggleCategoryLock('live');
  expect(library.pinHash).toBeNull();
  expect(library.lockedGroups.size).toBe(0);
  expect(notify).toHaveBeenCalledWith('The two PINs differ');
});

it('requires a valid unlock to remove the PIN and clears all locks together', async () => {
  ask.mockResolvedValueOnce('0012').mockResolvedValueOnce('0012');
  await toggleCategoryLock('films');
  await toggleCategoryLock('sports');
  expect(ask).toHaveBeenCalledTimes(2);
  library.unlocked = false;
  ask.mockResolvedValueOnce(null).mockResolvedValueOnce('12').mockResolvedValueOnce('0012');
  await removePin();
  await removePin();
  expect(library.isLocked('films')).toBe(true);
  expect(library.isLocked('sports')).toBe(true);
  await removePin();
  expect(library.lockedGroups.size).toBe(0);
  expect(library.pinHash).toBeNull();
  expect(library.unlocked).toBe(false);
});

it('shows the remaining wait without accepting another attempt', async () => {
  vi.spyOn(Date, 'now').mockReturnValue(1000);
  library.pinHash = '0'.repeat(64);
  ask.mockResolvedValue('incorrect');
  for (let i = 0; i < 6; i++) expect(await unlock()).toBe(false);
  expect(ask).toHaveBeenCalledTimes(5);
  expect(notify).toHaveBeenLastCalledWith('Try again in 30 seconds');
});
