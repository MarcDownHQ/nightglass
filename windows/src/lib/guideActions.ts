import { t } from './i18n.svelte';
import { library } from './library.svelte';
import type { LiveItem, Programme } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { displayName, duration, hm, startsLabel } from './theme';

/** Sets or cancels the reminder of a coming programme, and says so. */
export function toggleReminder(item: LiveItem, p: Programme) {
  library.toggleReminder({ channel: item.id, channelName: displayName(item.channel.name), title: p.title, start: p.start, end: p.end });
  player.notify(library.hasReminder(item.id, p.start) ? t('Reminder set for {time}', { time: hm(p.start) }) : t('Reminder cancelled'));
}

/** "45 min", "1 h 30 min". */
export function programmeLength(p: Programme): string {
  return duration(p.end - p.start);
}

/** Where a programme stands: finished (and whether it can be replayed), on now, or coming. */
export function programmeState(item: LiveItem, p: Programme, now = store.now): string {
  if (p.end <= now) return store.canReplay(item, p, now) ? t('Finished · available in replay') : t('Finished');
  if (p.start <= now) return t('On now · {time} left', { time: duration(p.end - now) });
  return startsLabel(p.start, now);
}

/**
 * What picking a programme does: a past one is replayed when the server keeps it, a coming one gets a reminder,
 * the one on now is watched with `watch`. By the clock of its label: it does what it says.
 */
export function actOnProgramme(item: LiveItem, p: Programme, watch: (item: LiveItem) => void) {
  const { now } = store;
  if (p.end <= now) {
    if (store.canReplay(item, p, now)) void store.playReplay(item, p);
  } else if (p.start > now) toggleReminder(item, p);
  else watch(item);
}
