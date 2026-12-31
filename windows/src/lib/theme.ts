import { dateLocale, t } from './i18n.svelte';
import { splitCountry } from './lineup';
import type { Programme } from './models';

/** The colour a channel or title is drawn with: one accent everywhere now, kept as a function for the callers. */
export function neon(_name: string): string {
  return 'var(--accent)';
}

/**
 * "FR | Alpe d'Huez TV HD (720p) [Not 24/7]" → "Alpe d'Huez TV": without the country prefix and the
 * quality, which comes back as a tag via `qualityTag`.
 */
export function displayName(name: string): string {
  const bare = splitCountry(name)
    .rest.replace(/\s*(\((\d{3,4}p|4K|HD|FHD|UHD|SD)\)|\[[^\]]*\])/gi, '')
    .replace(/(\s+(4K|UHD|FHD|HD|SD|HEVC|H\.?265))+\s*$/i, '')
    .trim();
  return bare || name.trim();
}

/** The quality a name announces, as a tag: 4K, FHD, HD or SD; nothing when it says nothing. */
export function qualityTag(name: string): string | null {
  // Some providers write it in superscript (« RMC ᴴᴰ », « ³⁸⁴⁰ᴾ »): NFKC turns those into plain letters and digits.
  name = name.normalize('NFKC');
  const m = name.match(/\((\d{3,4})p\)|\b(\d{3,4})p\b/i);
  if (m) {
    const n = Number(m[1] ?? m[2]);
    return n >= 2160 ? '4K' : n >= 1080 ? 'FHD' : n >= 720 ? 'HD' : 'SD';
  }
  const t = name.match(/\b(4K|UHD|FHD|HD|SD)\b/i)?.[1].toUpperCase();
  return t === 'UHD' ? '4K' : (t ?? null);
}

export function initials(name: string): string {
  return displayName(name)
    .split(/\s+/)
    .map((w) => w[0] ?? '')
    .slice(0, 2)
    .join('')
    .toUpperCase();
}

const clocks = new Map<string | undefined, Intl.DateTimeFormat>();

/** Hours and minutes of a Unix time, in the user's locale: "8:05 PM" on a 12-hour clock, "08:05" on a 24-hour one. */
export function hm(seconds: number): string {
  const locale = dateLocale();
  let format = clocks.get(locale);
  if (!format) {
    const { hour12 } = new Intl.DateTimeFormat(locale, { hour: 'numeric' }).resolvedOptions();
    format = new Intl.DateTimeFormat(locale, { hour: hour12 ? 'numeric' : '2-digit', minute: '2-digit' });
    clocks.set(locale, format);
  }
  return format.format(seconds * 1000);
}

export function duration(seconds: number): string {
  const m = Math.max(0, Math.round(seconds / 60));
  if (m < 60) return t('{m} min', { m });
  const h = Math.floor(m / 60);
  return m % 60 ? t('{h} h {m} min', { h, m: m % 60 }) : t('{h} h', { h });
}

export function whenLabel(seconds: number, now: number): string {
  const day = new Date(seconds * 1000);
  if (day.toDateString() === new Date(now * 1000).toDateString()) return hm(seconds);
  return `${day.toLocaleDateString(dateLocale(), { weekday: 'short' })} ${hm(seconds)}`;
}

export function dateLabel(seconds: number, options: Intl.DateTimeFormatOptions): string {
  const text = new Date(seconds * 1000).toLocaleDateString(dateLocale(), options);
  return text.charAt(0).toLocaleUpperCase() + text.slice(1);
}

const decimals = new Map<string | undefined, Intl.NumberFormat>();

export function decimal(n: number): string {
  const locale = dateLocale();
  let format = decimals.get(locale);
  if (!format) decimals.set(locale, (format = new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false })));
  return format.format(n);
}

export function timeColumn(): string {
  return `${hm(new Date(2020, 0, 1, 22, 0).getTime() / 1000).length}ch`;
}

export function startsLabel(start: number, now: number): string {
  const minutes = Math.ceil((start - now) / 60);
  if (minutes < 60) return t('Starts in {n} min', { n: Math.max(1, minutes) });
  const day = new Date(start * 1000);
  if (day.toDateString() === new Date(now * 1000).toDateString()) return t('Starts at {time}', { time: hm(start) });
  return t('Starts {day} at {time}', { day: day.toLocaleDateString(dateLocale(), { weekday: 'short' }), time: hm(start) });
}

export function progress(p: Programme, now: number): number {
  return Math.min(1, Math.max(0, (now - p.start) / (p.end - p.start)));
}

export function clock(s: number): string {
  if (!Number.isFinite(s) || s < 0) return '--:--';
  const i = Math.floor(s);
  const two = (n: number) => String(n).padStart(2, '0');
  return i >= 3600 ? `${Math.floor(i / 3600)}:${two(Math.floor(i / 60) % 60)}:${two(i % 60)}` : `${two(Math.floor(i / 60))}:${two(i % 60)}`;
}
