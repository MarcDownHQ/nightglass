import { afterEach, describe, expect, it } from 'vitest';
import { dateLocale, i18n, LANGUAGES, languageName, LOCALES, plural, t } from './i18n.svelte';

/** The interface's source files, as text. */
const SOURCES = import.meta.glob(['./*.svelte', './*.ts', '../App.svelte', '../tv/*.svelte', '../tv/*.ts', '../phone/*.svelte', '../phone/*.ts', '!./*.test.ts', '!../*/*.test.ts'], { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

/** Every string the interface passes to t() as a literal. */
function usedKeys(): Map<string, string> {
  const keys = new Map<string, string>();
  for (const [f, src] of Object.entries(SOURCES)) {
    for (const m of src.matchAll(/\bt\(\s*'((?:[^'\\]|\\.)*)'/g)) keys.set(m[1].replace(/\\\\/g, '\\'), f);
    for (const m of src.matchAll(/\bplural\([^,]+,\s*'([^']+)',\s*'([^']+)'/g)) {
      keys.set(m[1], f);
      keys.set(m[2], f);
    }
    for (const m of src.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) keys.set(m[1], f);
  }
  return keys;
}

const device = i18n.device;
afterEach(() => {
  i18n.device = device;
  i18n.set('auto');
});

const dictionaries = Object.entries(LOCALES).filter(([id]) => id !== 'en');
const keys = usedKeys();
const allKeys = new Set([...keys.keys(), ...dictionaries.flatMap(([, locale]) => Object.keys(locale.messages))]);

describe.each(dictionaries)('%s translations', (_, locale) => {
  const messages: typeof i18n.current.messages = locale.messages;

  it('covers literal, plural and shared dynamic keys', () => {
    const missing = [...allKeys].filter(k => !Object.hasOwn(messages, k)).map(k => [k, keys.get(k)]);
    expect(missing).toEqual([]);
  });

  it('keeps named placeholders in every form', () => {
    const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map(m => m[1]).sort();
    for (const [key, entry] of Object.entries(messages)) {
      for (const value of typeof entry === 'string' ? [entry] : Object.values(entry)) {
        expect(value.trim(), key).not.toBe('');
        expect(names(value), key).toEqual(names(key));
      }
    }
  });
});

describe('language selection', () => {
  it('follows device changes until a manual selection and retains regional preferences', () => {
    i18n.device = 'th-TH';
    expect(i18n.lang).toBe('th');
    expect(dateLocale()).toBe('th-TH');
    expect(LANGUAGES.map(languageName)).toEqual(expect.arrayContaining(['ตามอุปกรณ์', 'English', 'Français', 'ไทย']));
    expect(t('Loading {name}…', { name: 'ข่าว' })).toBe('กำลังโหลด ข่าว…');
    expect(i18n.current.site).toBe('en');
    i18n.set('fr');
    expect(dateLocale()).toBe('fr');
    i18n.device = 'fr-CA';
    expect(dateLocale()).toBe('fr-CA');
    i18n.device = 'de-DE';
    expect(i18n.lang).toBe('fr');
    i18n.set('auto');
    expect(i18n.lang).toBe('en');
  });

  it('falls back to the English key with substitutions and leaves unknown tokens alone', () => {
    i18n.set('th');
    expect(t('Unknown {name} {missing}', { name: 'ABC' })).toBe('Unknown ABC {missing}');
    expect(t('constructor')).toBe('constructor');
    expect(t('Channel {n}', { n: '01000' })).toBe('ช่อง 01000');
  });

  it('uses the locale for counts and plural categories', () => {
    const channels = (n: number) => plural(n, '{n} channel', '{n} channels');
    i18n.set('en');
    expect([0, 1, 2].map(channels)).toEqual(['0 channels', '1 channel', '2 channels']);
    i18n.set('fr');
    expect([0, 1, 2].map(channels)).toEqual(['0 chaîne', '1 chaîne', '2 chaînes']);
    i18n.set('th');
    expect([0, 1, 12345].map(channels)).toEqual(['0 ช่อง', '1 ช่อง', '12,345 ช่อง']);
    expect(plural(1, 'one', 'other')).toBe('other');
    expect(plural(2, 'Expires in {n} day ({date})', 'Expires in {n} days ({date})', { date: 'X' })).toBe('หมดอายุใน 2 วัน (X)');
  });
});

describe('French', () => {
  it('keeps a sign with the word before it at the end of a line', () => {
    i18n.set('fr');
    const plain = Object.keys(LOCALES.fr.messages).filter((en) => / [:;?!»]|« /.test(t(en)));
    expect(plain).toEqual([]);
    expect(t('OK: open the keyboard')).toContain('OK\u00a0:');
    i18n.set('en');
  });

  it('fills placeholders and follows the language', () => {
    i18n.set('fr');
    expect(t('Loading {name}…', { name: 'Arte' })).toBe('Chargement de Arte…');
    i18n.set('en');
    expect(t('Loading {name}…', { name: 'Arte' })).toBe('Loading Arte…');
  });
});
