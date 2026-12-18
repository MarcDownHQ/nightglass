import { invoke } from '@tauri-apps/api/core';
import { ask } from '@tauri-apps/plugin-dialog';
import { t } from './i18n.svelte';

export async function prepareKeychain(): Promise<boolean> {
  const title = t('Keychain access for Nightglass');
  const cancelLabel = t('Quit Nightglass');
  let interactive = false;
  for (;;) {
    try {
      const service = await invoke<string | null>('keychain_prepare', { interactive });
      if (!service) return true;
      const explanation = [
        t('Nightglass needs the encryption key in “{service}” to open your saved sources. macOS may ask for permission again after an update.', { service }),
        t('In the macOS dialog, enter your login keychain password and choose Allow. Nightglass never sees your Mac password.'),
      ].join('\n\n');
      if (!(await ask(explanation, { title, kind: 'warning', okLabel: t('Continue'), cancelLabel }))) return false;
      interactive = true;
    } catch {
      if (!(await ask(t('Nightglass could not access the Keychain. Your saved sources are unchanged.'), {
        title, kind: 'warning', okLabel: t('Retry'), cancelLabel,
      }))) return false;
    }
  }
}
