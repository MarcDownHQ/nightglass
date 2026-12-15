import { invoke } from '@tauri-apps/api/core';
import { ask } from '@tauri-apps/plugin-dialog';
import { t } from './i18n.svelte';

interface Migration {
  legacy?: boolean;
  available?: boolean;
  prefs?: string;
}

const transfer = (operation: string, prefs?: string) => invoke<Migration>('android_migration', { operation, prefs });

export async function androidMigration(): Promise<'start' | 'ready' | 'reload'> {
  let state = await transfer('status');
  if (state.legacy) {
    const pairs = Object.entries(localStorage).filter(([key]) => key !== 'nearby' && key !== 'movedAway');
    await transfer('prepare', JSON.stringify(Object.fromEntries(pairs)));
    return 'ready';
  }
  if (state.available) {
    const copy = await ask(t('Copy sources, settings and plugins from your previous Nightglass installation?'), {
      okLabel: t('Copy data'), cancelLabel: t('Not now'),
    });
    if (!copy) return 'start';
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
    return 'reload';
  }
  return 'start';
}
