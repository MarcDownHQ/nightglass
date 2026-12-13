import { lang, setLanguage } from '../tv/screen';
import type { Lang } from '../tv/schedule';
import { $$ } from './ui';

// Both routes use the same Astro components. Only swap the marked copy and
// attributes, keeping the live controls, canvases and their listeners intact.
const slots = $$('[data-i18n]');
const pages = new Map<Lang, HTMLElement[]>([[lang, slots.map((el) => el.cloneNode(true) as HTMLElement)]]);
let request = 0;

async function translationsFor(next: Lang, path: string) {
  const cached = pages.get(next);
  if (cached) return cached;
  const response = await fetch(path);
  if (!response.ok) throw new Error('Language unavailable');
  const page = new DOMParser().parseFromString(await response.text(), 'text/html');
  const translations = $$('[data-i18n]', page);
  if (
    page.documentElement.lang !== next ||
    slots.length !== translations.length ||
    slots.some((el, i) => el.tagName !== translations[i].tagName || el.dataset.i18n !== translations[i].dataset.i18n)
  ) {
    throw new Error('Page has changed');
  }
  pages.set(next, translations);
  return translations;
}

async function change(url: URL, push: boolean) {
  const id = ++request;
  const next = url.pathname === '/fr/' ? 'fr' : 'en';
  if (next === lang) return;
  const translations = await translationsFor(next, url.pathname);
  if (id !== request) return;

  const anchor = document.elementFromPoint(innerWidth / 2, innerHeight / 2)?.closest('#tg, #mv, #epg, [data-section], footer');
  const top = anchor?.getBoundingClientRect().top;
  slots.forEach((el, i) => {
    const source = translations[i];
    for (const key of (el.dataset.i18n || 'text').split(' ')) {
      if (key === 'text') el.replaceChildren(...Array.from(source.childNodes, (node) => node.cloneNode(true)));
      else el.setAttribute(key, source.getAttribute(key)!);
    }
  });
  document.documentElement.lang = next;
  setLanguage(next);
  if (push) history.pushState(null, '', url);
  document.dispatchEvent(new Event('localechange'));
  if (anchor && top !== undefined) scrollBy({ top: anchor.getBoundingClientRect().top - top, behavior: 'instant' });
}

document.addEventListener('click', (event) => {
  if (event.defaultPrevented || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const link = (event.target as Element).closest<HTMLAnchorElement>('[data-language]');
  if (!link) return;
  event.preventDefault();
  const url = new URL(link.href);
  url.hash = location.hash;
  url.search = location.search;
  change(url, true).catch(() => location.assign(url));
});
addEventListener('popstate', () => change(new URL(location.href), false).catch(() => location.reload()));
