import { invoke } from '@tauri-apps/api/core';
import { ask, message } from '@tauri-apps/plugin-dialog';
import { t } from './i18n.svelte';

interface Migration {
  legacy?: boolean;
  available?: boolean;
  prefs?: string;
}

const transfer = (operation: string, prefs?: string) => invoke<Migration>('android_migration', { operation, prefs });

export async function androidMigration(): Promise<boolean> {
  try {
    let state = await transfer('status');
    if (state.legacy) {
      const pairs = Object.entries(localStorage).filter(([key]) => key !== 'nearby' && key !== 'movedAway');
      await transfer('prepare', JSON.stringify(Object.fromEntries(pairs)));
      await message(t('Your settings and plugins are ready. Open the new Nightglass app to copy them.'));
      return false;
    }
    if (state.available) {
      if (!(await ask(t('Copy sources, settings and plugins from your previous Nightglass installation?')))) {
        await transfer('skip');
        return false;
      }
      state = await transfer('copy');
      if (!state.prefs) throw new Error();
    }
    if (state.prefs) {
      const prefs: Record<string, string> = JSON.parse(state.prefs);
      for (const [key, value] of Object.entries(prefs)) {
        if (key !== 'nearby' && key !== 'movedAway' && localStorage.getItem(key) === null) localStorage.setItem(key, value);
      }
      await invoke('plugins_reload');
      await transfer('finish');
      return true;
    }
  } catch {
    await message(t('Could not copy Nightglass data. Keep the previous app installed and try again.'), { kind: 'error' });
  }
  return false;
}
