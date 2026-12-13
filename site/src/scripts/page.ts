import { $$ } from './ui';

const links = $$<HTMLAnchorElement>('[data-rail]');
const observer = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      for (const link of links) {
        if (link.dataset.rail === entry.target.id) link.setAttribute('aria-current', 'true');
        else link.removeAttribute('aria-current');
      }
    }
  },
  { rootMargin: '-45% 0px -55% 0px' },
);
for (const section of $$('[data-section]')) observer.observe(section);
