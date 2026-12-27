import { createChannel, Importance, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';
import { invoke } from '@tauri-apps/api/core';
import { device } from './device.svelte';
import { t } from './i18n.svelte';
import { REMIND_BEFORE, type Reminder } from './library.svelte';
import { ANDROID, MOBILE } from './platform';
import { player } from './player.svelte';
import { hm } from './theme';

/** Also in Reminders.kt. */
const CHANNEL = 'reminders';

/** A phone stops the page behind other apps: its reminders are left with the system. */
export function heldBySystem(): boolean {
  return MOBILE && device.detected === 'phone';
}

const words = (r: Reminder) => ({ title: t('{title} starts', { title: r.title }), body: t('{time} on {channel}', { time: hm(r.start), channel: r.channelName }) });

/** The plugin's own check repeats the first answer, and on Android its request never returns once Settings granted it. */
async function allowed(ask: boolean): Promise<boolean> {
  return (await invoke('plugin:notification|is_permission_granted')) === true || (ask && (await requestPermission()) === 'granted');
}

/** At once, from an app that keeps running in the background. */
export async function alertNow(r: Reminder): Promise<void> {
  try {
    if (await allowed(true)) sendNotification(words(r));
  } catch (e) {
    console.warn(`notification: ${e}`);
  }
}

/** The same for the same reminder, whenever the app starts. Android takes 31 bits. */
function idOf(r: Reminder): number {
  let hash = 0x811c9dc5;
  for (const c of `${r.start}|${r.channel}`) hash = Math.imul(hash ^ c.codePointAt(0)!, 0x01000193);
  return hash >>> 1;
}

let known: number | null = null;
let turn = Promise.resolve();

/** Leaves `list` with the system, in place of what it had. A reminder just added asks for the permission. */
export function holdReminders(list: Reminder[]): Promise<void> {
  if (!heldBySystem()) return turn;
  const added = known !== null && list.length > known;
  known = list.length;
  turn = turn.then(() => hold(list, added)).catch((e) => console.warn(`reminders: ${e}`));
  return turn;
}

async function hold(list: Reminder[], ask: boolean): Promise<void> {
  if (!(await allowed(ask))) {
    if (ask) player.notify(t('Reminder set. Allow notifications to be told outside Nightglass too.'), 5000);
    return;
  }
  const coming = list
    .map((r) => ({ id: idOf(r), ...words(r), at: (r.start - REMIND_BEFORE) * 1000, until: r.end * 1000 }))
    .filter((r) => r.at > Date.now());
  if (ANDROID) await createChannel({ id: CHANNEL, name: t('Reminders'), importance: Importance.High });
  await invoke('hold_reminders', { reminders: coming });
}
