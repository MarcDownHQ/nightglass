import { t } from './i18n.svelte';
import type { Genre, TitleOptions, TitlePicks } from './models';
import type { Title } from './onlineTitles';

export const NO_PICKS: TitlePicks = { genre: null, year: null, country: null };
export const NO_OPTIONS: TitleOptions = { genres: [], years: [], countries: [] };

export const GENRES: Record<Genre, string> = {
  action: 'Action',
  adventure: 'Adventure',
  animation: 'Animation',
  biography: 'Biography',
  comedy: 'Comedy',
  crime: 'Crime',
  documentary: 'Documentary',
  drama: 'Drama',
  family: 'Family',
  fantasy: 'Fantasy',
  history: 'History',
  horror: 'Horror',
  music: 'Music',
  mystery: 'Mystery',
  reality: 'Reality TV',
  romance: 'Romance',
  scifi: 'Science fiction',
  sport: 'Sport',
  thriller: 'Thriller',
  war: 'War',
  western: 'Western',
};
export const genreLabel = (genre: Genre) => t(GENRES[genre]);

export const picked = (picks: TitlePicks) => picks.genre !== null || picks.year !== null || picks.country !== null;

/** What there is to pick from among `items`, as `titles.rs` finds it: the latest years and the largest countries first. */
export function titleOptions<T>(items: T[], info: (item: T) => Title): TitleOptions {
  const genres = new Set<Genre>();
  const years = new Set<number>();
  const countries = new Map<string, number>();
  for (const item of items) {
    const title = info(item);
    for (const genre of title.genres ?? []) genres.add(genre);
    if (title.year) years.add(title.year);
    if (title.country) countries.set(title.country, (countries.get(title.country) ?? 0) + 1);
  }
  return {
    genres: [...genres],
    years: [...years].sort((a, b) => b - a),
    countries: [...countries].sort((a, b) => b[1] - a[1]).map(([code]) => code),
  };
}

export function pickTitles<T>(items: T[], info: (item: T) => Title, picks: TitlePicks): T[] {
  if (!picked(picks)) return items;
  const { genre, year, country } = picks;
  return items.filter((item) => {
    const title = info(item);
    return (genre === null || !!title.genres?.includes(genre)) && (year === null || title.year === year) && (country === null || title.country === country);
  });
}
