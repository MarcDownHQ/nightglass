import { t } from './i18n.svelte';
import { library, type Reminder } from './library.svelte';
import { categoryKey } from './lineup';
import type { LiveItem } from './models';
import { nav } from './nav.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { displayName } from './theme';
import { multiview } from './tilesState.svelte';
import { locked } from './widevine.svelte';

/** How long an answer stays in the banner, in milliseconds. */
const SAID_FOR = 5000;

/** The programs the user asked about that are starting. */
class Reminders {
  /** Why a reminder that stays could not be followed. */
  private said = $state.raw<{ to: Reminder; text: string } | null>(null);
  private saying: ReturnType<typeof setTimeout> | undefined;

  /** Those still worth offering: one that waited behind a menu may be over. */
  get offered(): Reminder[] {
    return library.due.filter(goesOn);
  }

  /** Takes in those that start now, and returns them. */
  check(): Reminder[] {
    return library.takeDue(Date.now() / 1000);
  }

  dismiss(r: Reminder) {
    library.due = library.due.filter((x) => x !== r);
  }

  note(r: Reminder): string | null {
    return this.said?.to === r ? this.said.text : null;
  }

  /** What plays gives way only to a channel that can be opened. */
  watch(r: Reminder): void {
    if (!goesOn(r)) return this.giveUp(r, t('{title} has ended', { title: r.title }));
    const item = store.find(r.channel);
    if (item) return this.open(r, item);
    const name = displayName(r.channelName);
    const source = store.sources.find((s) => r.channel.startsWith(s.id));
    const catalog = source && store.catalogs[source.id];
    const group = catalog?.channels.find((c) => source!.id + c.id === r.channel)?.group;
    if (store.loadingSources || store.sourcesError || (source && !catalog)) this.say(r, t('{name} is not available right now', { name }));
    else if (group && library.isLocked(categoryKey(group))) this.say(r, t('{name} is behind the parental PIN', { name }));
    else this.giveUp(r, t('{name} is no longer in your channels', { name }));
  }

  private open(r: Reminder, item: LiveItem): void {
    if (locked(item.channel)) return store.barredFrom(item.id, item.channel.name, async () => {
      this.watch(r);
      if (nav.focusChannel !== r.channel) store.givenUp();
    });
    this.dismiss(r);
    nav.focusChannel = r.channel;
    nav.section = 'live';
    if (multiview.open) void multiview.close('replace');
  }

  private say(to: Reminder, text: string) {
    clearTimeout(this.saying);
    this.said = { to, text };
    this.saying = setTimeout(() => (this.said = null), SAID_FOR);
  }

  private giveUp(r: Reminder, why: string) {
    this.dismiss(r);
    player.notify(why, 5000);
  }
}

function goesOn(r: Reminder): boolean {
  return r.end > Date.now() / 1000;
}

export const reminders = new Reminders();
