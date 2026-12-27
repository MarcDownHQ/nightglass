import { invoke } from '@tauri-apps/api/core';
import type { Info } from './models';
import { duration } from './theme';

/** The provider gives a YouTube video id, or sometimes the whole address. */
export function trailerUrl(trailer: string): string {
  return /^https?:\/\//.test(trailer) ? trailer : `https://www.youtube.com/watch?v=${trailer}`;
}

/** Hands the trailer to the system: on a TV, the YouTube app. */
export function openTrailer(trailer: string): Promise<void> {
  return invoke<void>('open_url', { url: trailerUrl(trailer) });
}

/** "2024 · 1 h 52 min · Action": the year, the length and the genre, when the provider says them. */
export function metaParts(info: Info | null): string[] {
  if (!info) return [];
  const year = info.release?.match(/\d{4}/)?.[0];
  const length = info.duration ? lengthLabel(info.duration) : undefined;
  return [year, length, info.genre].filter((p): p is string => !!p);
}

/** "01:52:10", "112", "112 min" and "1h 52m" are all 1 h 52 min; any other text is kept as the provider wrote it. */
function lengthLabel(length: string): string {
  const clock = length.match(/^(\d+):(\d{2})(?::\d{2})?$/);
  if (clock) return duration(Number(clock[1]) * 3600 + Number(clock[2]) * 60);
  const words = length.trim().match(/^(?:(\d+)\s*h(?:rs?|ours?)?\.?)?\s*(?:(\d+)\s*(?:m(?:ins?|inutes?)?\.?)?)?$/i);
  return words?.[1] || words?.[2] ? duration(Number(words[1] ?? 0) * 3600 + Number(words[2] ?? 0) * 60) : length;
}
