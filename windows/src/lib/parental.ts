import { t } from './i18n.svelte';
import { prompt } from './dialogs.svelte';
import { library } from './library.svelte';
import { player } from './player.svelte';

async function savePin(pin: string) {
  try {
    return await library.setPin(pin);
  } catch {
    player.notify(t('Could not save the PIN'));
    return false;
  }
}

export async function changePin() {
  if (!(await unlock())) return;
  const pin = await prompt.ask(t('New parental PIN'), '', { secret: true });
  if (pin) await savePin(pin);
}

/**
 * Before changing what the PIN guards: makes one when there is none, else asks for it (once per
 * session). False when the user cancels or types it wrong.
 */
export async function unlock(): Promise<boolean> {
  if (!library.pinHash) {
    const pin = await prompt.ask(t('Choose a parental PIN'), '', { secret: true });
    if (!pin) return false;
    const again = await prompt.ask(t('Type the PIN again'), '', { secret: true });
    if (again !== pin) {
      player.notify(t('The two PINs differ'));
      return false;
    }
    if (!(await savePin(pin))) return false;
    library.unlocked = true;
    return true;
  }
  if (library.unlocked) return true;
  if (library.pinDelay) {
    player.notify(t('Try again in {seconds} seconds', { seconds: library.pinDelay }));
    return false;
  }
  const pin = await prompt.ask(t('Parental PIN'), '', { secret: true });
  if (pin === null) return false;
  try {
    if (await library.checkPin(pin)) {
      library.unlocked = true;
      return true;
    }
    player.notify(t('Wrong PIN'));
  } catch {
    player.notify(t('Could not verify the PIN'));
  }
  return false;
}

/** Puts a category behind the PIN, or takes it out. */
export async function toggleCategoryLock(key: string) {
  if (!(await unlock())) return;
  library.toggleLock(key);
  player.notify(library.lockedGroups.has(key) ? t('Locked: hidden until the PIN is typed') : t('Unlocked'));
}

/** Removes the PIN and every lock. */
export async function removePin() {
  if (!(await unlock())) return;
  for (const key of [...library.lockedGroups]) library.toggleLock(key);
  await library.setPin(null);
  library.unlocked = false;
  player.notify(t('PIN removed'));
}
