import { t } from './i18n.svelte';
import { library } from './library.svelte';
import type { LiveItem, Programme } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { displayName, hm } from './theme';

/** Sets or cancels the reminder of a coming programme, and says so. */
export function toggleReminder(item: LiveItem, p: Programme) {
  library.toggleReminder({ channel: item.id, channelName: displayName(item.channel.name), title: p.title, start: p.start, end: p.end });
  player.notify(library.hasReminder(item.id, p.start) ? t('Reminder set for {time}', { time: hm(p.start) }) : t('Reminder cancelled'));
}

/** "45 min", "1 h 30". */
export function programmeLength(p: Programme): string {
  const m = Math.max(0, Math.round((p.end - p.start) / 60));
  return m >= 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}` : `${m} min`;
}

/** Where a programme stands: finished (and whether it can be replayed), on now, or coming. */
export function programmeState(item: LiveItem, p: Programme, now = store.now): string {
  const minutes = (s: number) => Math.max(0, Math.round(s / 60));
  if (p.end <= now) return store.canReplay(item, p, now) ? t('Finished · available in replay') : t('Finished');
  if (p.start <= now) return t('On now · {n} min left', { n: minutes(p.end - now) });
  return t('Starts in {n} min', { n: minutes(p.start - now) });
}

/**
 * What picking a programme does: a past one is replayed when the server keeps it, a coming one gets a reminder,
 * the one on now is watched with `watch`.
 */
export function actOnProgramme(item: LiveItem, p: Programme, watch: (item: LiveItem) => void) {
  const now = Date.now() / 1000;
  if (p.end <= now) {
    if (store.canReplay(item, p, now)) void store.playReplay(item, p);
  } else if (p.start > now) toggleReminder(item, p);
  else watch(item);
}
