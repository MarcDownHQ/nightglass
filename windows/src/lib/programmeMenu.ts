import { toggleReminder } from './guideActions';
import { t } from './i18n.svelte';
import { library } from './library.svelte';
import { contextMenu, type MenuEntry } from './menuState.svelte';
import type { LiveItem, Programme } from './models';
import { nav } from './nav.svelte';
import { store } from './store.svelte';
import { hm } from './theme';

export function programmeMenu(e: MouseEvent, item: LiveItem, p: Programme, open: (item: LiveItem) => void) {
  const now = store.now;
  const entries: MenuEntry[] = [{ heading: `${hm(p.start)} – ${hm(p.end)} · ${p.title}` }];
  if (p.start <= now && p.end > now) entries.push({ label: t('Watch live'), icon: '', action: () => open(item) });
  if (store.canReplay(item, p)) {
    entries.push({ label: p.end > now ? t('Watch from the start') : t('Replay'), icon: '', action: () => void store.playReplay(item, p) });
  }
  if (p.start > now) {
    entries.push({
      label: library.hasReminder(item.id, p.start) ? t('Cancel the reminder') : t('Remind me'),
      icon: '',
      action: () => toggleReminder(item, p),
    });
  }
  if (nav.section !== 'guide') {
    entries.push({
      label: t('Show in the guide'),
      icon: '',
      action: () => {
        nav.guideStart = p.start;
        nav.guideChannel = item.id;
        nav.section = 'guide';
      },
    });
  }
  contextMenu.open(e, entries);
}
