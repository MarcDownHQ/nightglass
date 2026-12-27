import { afterEach, expect, it, vi } from 'vitest';
import { covered, dismisses, startOf } from './dialogs.svelte';

afterEach(() => vi.unstubAllGlobals());

it('gives Escape to the window on top, once', () => {
  const organize = {} as HTMLElement;
  const pin = {} as HTMLElement;
  let open = [organize, pin];
  vi.stubGlobal('document', { querySelectorAll: () => open });
  const key = (name: string, defaultPrevented = false) => ({ key: name, defaultPrevented }) as KeyboardEvent;
  expect(dismisses(key('Escape'), organize)).toBe(false);
  expect(dismisses(key('Escape'), pin)).toBe(true);
  expect(dismisses(key('Enter'), pin)).toBe(false);
  open = [organize];
  expect(dismisses(key('Escape', true), organize)).toBe(false);
  expect(dismisses(key('Escape'), organize)).toBe(true);
  expect(dismisses(key('Escape'), undefined)).toBe(false);
});

it('starts a window on its main action, never on a field further down while that one is disabled', () => {
  const control = (disabled = false, header = false) =>
    ({ matches: () => disabled, closest: () => (header ? {} : null) }) as unknown as HTMLElement;
  const close = control(false, true);
  const field = control();
  const dialog = (main: HTMLElement | null) => ({ querySelector: () => main, tabIndex: 0 }) as unknown as HTMLElement;
  const trial = control();
  expect(startOf(dialog(trial), [close, field, trial])).toBe(trial);
  const busy = dialog(control(true));
  expect(startOf(busy, [close, field])).toBe(busy);
  expect(busy.tabIndex).toBe(-1);
  expect(startOf(dialog(null), [close, field])).toBe(field);
  expect(startOf(dialog(null), [close])).toBe(close);
});

it('keeps the keys from the page while a window or a menu is open, except for the one named', () => {
  const search = { matches: (selector: string) => selector === '.palette' };
  const help = { matches: () => false };
  let open: unknown[] = [];
  vi.stubGlobal('document', { querySelectorAll: () => open });
  expect(covered()).toBe(false);
  open = [search];
  expect(covered()).toBe(true);
  expect(covered('.palette')).toBe(false);
  open = [search, help];
  expect(covered('.palette')).toBe(true);
});
