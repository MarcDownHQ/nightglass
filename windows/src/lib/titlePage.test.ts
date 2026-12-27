import { afterEach, expect, it, vi } from 'vitest';
import type { Episode, SeriesItem } from './models';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { episodeKey, library } from './library.svelte';
import { nextEpisode } from './titlePage.svelte';

const item = { id: 's1' } as SeriesItem;
const episode = (season: number | null, number: number | null) => ({ id: `${season}-${number}`, title: '', season, number, stream: '', plot: null }) as Episode;
const episodes = [episode(null, null), episode(2, 1), episode(1, 2), episode(1, 1)];
const play = (e: Episode, position: number) => library.record(episodeKey(item.id, e), { kind: 'episode', series: item.id, episode: e }, position, 600, true);

afterEach(() => (library.progress = {}));

it('carries on with the unfinished episode, then the first not watched, then the first', () => {
  expect(nextEpisode(item, [])).toBeUndefined();
  expect(nextEpisode(item, episodes)?.id).toBe('1-1');
  play(episodes[3], 600);
  expect(nextEpisode(item, episodes)?.id).toBe('1-2');
  play(episodes[1], 200);
  expect(nextEpisode(item, episodes)?.id).toBe('2-1');
  for (const e of episodes) play(e, 600);
  expect(nextEpisode(item, episodes)?.id).toBe('1-1');
});

it('resumes the episode watched last, as Continue watching does', () => {
  vi.useFakeTimers();
  play(episodes[3], 120);
  vi.advanceTimersByTime(60_000);
  play(episodes[1], 120);
  expect(nextEpisode(item, episodes)?.id).toBe('2-1');
  expect(library.continuing[0][0]).toBe(episodeKey(item.id, episodes[1]));
  vi.advanceTimersByTime(60_000);
  play(episodes[3], 180);
  expect(nextEpisode(item, episodes)?.id).toBe('1-1');
  vi.useRealTimers();
});

it('goes on after the last episode watched, whatever was skipped before it', () => {
  play(episodes[2], 600);
  expect(nextEpisode(item, episodes)?.id).toBe('2-1');
  play(episodes[1], 600);
  play(episodes[0], 600);
  expect(nextEpisode(item, episodes)?.id).toBe('1-1');
});
