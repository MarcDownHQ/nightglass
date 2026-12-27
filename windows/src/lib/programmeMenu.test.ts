import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import type { LiveItem, Programme } from './models';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { actOnProgramme, programmeLength, programmeState } from './guideActions';
import { library } from './library.svelte';
import { contextMenu, type MenuEntry } from './menuState.svelte';
import { nav } from './nav.svelte';
import { programmeMenu } from './programmeMenu';
import { store } from './store.svelte';
import { startsLabel } from './theme';

const item = { id: 'a', channel: { name: 'City One', catchupWindow: 86_400 } } as LiveItem;
const programme = (start: number, end: number) => ({ title: 'News', start: store.now + start, end: store.now + end }) as Programme;

let opened: MenuEntry[] = [];
beforeEach(() => vi.spyOn(contextMenu, 'open').mockImplementation((_e, entries) => void (opened = entries as MenuEntry[])));
afterEach(() => vi.restoreAllMocks());
const labels = (p: Programme) => {
  programmeMenu({} as MouseEvent, item, p, () => {});
  return opened.flatMap((e) => ('label' in e ? [e.label] : []));
};

it('offers the guide everywhere but in the guide', () => {
  nav.section = 'live';
  expect(labels(programme(3600, 7200))).toEqual(['Remind me', 'Show in the guide']);
  nav.section = 'guide';
  expect(labels(programme(3600, 7200))).toEqual(['Remind me']);
  expect(labels(programme(-600, 600))).toEqual(['Watch live', 'Watch from the start']);
  expect(labels(programme(-7200, -3600))).toEqual(['Replay']);
});

it('says where a programme stands in hours and minutes', () => {
  expect(programmeLength(programme(0, 5400))).toBe('1 h 30 min');
  expect(programmeState(item, programme(-600, 5400))).toBe('On now · 1 h 30 min left');
  expect(programmeState(item, programme(-7200, -3600))).toBe('Finished · available in replay');
  expect(programmeState({ ...item, channel: { ...item.channel, catchupWindow: null } }, programme(-7200, -3600))).toBe('Finished');
  const later = programme(7200, 9000);
  expect(programmeState(item, later)).toBe(startsLabel(later.start, store.now));
});

it('does what the label says until the label changes, when a program has just started', () => {
  const p = programme(20, 1800);
  const watch = vi.fn();
  library.reminders = [];
  vi.spyOn(Date, 'now').mockReturnValue((store.now + 25) * 1000);
  actOnProgramme(item, p, watch);
  expect(library.hasReminder(item.id, p.start)).toBe(true);
  actOnProgramme(item, p, watch);
  expect(library.hasReminder(item.id, p.start)).toBe(false);
  expect(watch).not.toHaveBeenCalled();
  store.now += 25;
  actOnProgramme(item, p, watch);
  expect(watch).toHaveBeenCalledOnce();
});

it('turns the clock of the labels over on the minute', async () => {
  vi.useFakeTimers({ now: new Date('2030-01-01T12:00:17.400Z') });
  vi.mocked(invoke).mockResolvedValue([]);
  await store.init();
  vi.advanceTimersByTime(12_600);
  expect(store.now % 30).toBe(0);
  vi.advanceTimersByTime(30_000);
  expect(new Date(store.now * 1000).toISOString()).toBe('2030-01-01T12:01:00.000Z');
  vi.useRealTimers();
});
