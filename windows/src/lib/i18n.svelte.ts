import { IOS } from './platform';
export { ANDROID } from './platform';
import { FR } from './fr';
import { TH } from './th';
import { prefs } from './prefs';

type Message = string | ({ other: string } & Partial<Record<Intl.LDMLPluralRule, string>>);
type Locale = { name: string; subtitles: string; site: 'en' | 'fr'; messages: Record<string, Message> };

const french = Object.fromEntries(Object.entries(FR).map(([en, fr]) => [en, fr.replace(/ (?=[:;?!»])/g, '\u00a0').replace(/« /g, '«\u00a0')]));

export const LOCALES = {
  en: { name: 'English', subtitles: 'eng', site: 'en', messages: {} },
  fr: { name: 'Français', subtitles: 'fra', site: 'fr', messages: french },
  th: { name: 'ไทย', subtitles: 'tha', site: 'en', messages: TH },
} satisfies Record<string, Locale>;

type Code = keyof typeof LOCALES;
export type Language = 'auto' | Code;
export const LANGUAGES: Language[] = ['auto', ...Object.keys(LOCALES) as Code[]];

export function languageName(id: Language): string {
  return id === 'auto' ? t('Same as the device') : LOCALES[id].name;
}

function supported(id: unknown): id is Code {
  return typeof id === 'string' && Object.prototype.hasOwnProperty.call(LOCALES, id);
}

const saved = prefs.json<unknown>('language', 'auto');

class I18n {
  choice = $state<Language>(supported(saved) ? saved : 'auto');
  device = $state(navigator.language || 'en');
  base = $derived(this.device.split('-')[0].toLowerCase());
  lang = $derived(this.choice !== 'auto' ? this.choice : supported(this.base) ? this.base : 'en');
  locale = $derived(this.base === this.lang ? this.device : this.lang);
  current: Locale = $derived(LOCALES[this.lang]);
  rules = $derived(new Intl.PluralRules(this.locale));
  numbers = $derived(new Intl.NumberFormat(this.locale));

  set(choice: Language) {
    this.choice = choice;
    prefs.setJson('language', choice);
    if (typeof document !== 'undefined') document.documentElement.lang = this.lang;
  }
}

export const i18n = new I18n();

/** macOS: ⌘ stands for Ctrl in shortcuts, and the window keeps its own buttons (traffic lights). */
export const MAC = !IOS && typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac OS');
/** The shortcut modifier pressed: Ctrl, or ⌘ on macOS. */
export function mod(e: KeyboardEvent): boolean {
  return e.ctrlKey || (MAC && e.metaKey);
}

type Vars = Record<string, string | number>;

export function t(text: string, vars?: Vars, category: Intl.LDMLPluralRule = 'other'): string {
  const messages = i18n.current.messages;
  const entry = Object.prototype.hasOwnProperty.call(messages, text) ? messages[text] : text;
  let out = typeof entry === 'string' ? entry : entry[category] ?? entry.other;
  if (MAC) out = out.replace(/\bCtrl[ +]?/g, '⌘').replace(/\bAlt /g, '⌥').replace(/\bF11\b/g, '⌃⌘F');
  return vars ? out.replace(/\{(\w+)\}/g, (m, k: string) => {
    if (!Object.prototype.hasOwnProperty.call(vars, k)) return m;
    const value = vars[k];
    return typeof value === 'number' ? i18n.numbers.format(value) : value;
  }) : out;
}

export function plural(n: number, one: string, many: string, vars?: Vars): string {
  const category = i18n.rules.select(n);
  return t(category === 'one' ? one : many, { ...vars, n }, category);
}

export function dateLocale(): string {
  return i18n.locale;
}
