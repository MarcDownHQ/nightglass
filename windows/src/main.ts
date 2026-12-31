import { ANDROID, IOS } from './lib/platform';
import { mount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './app.css';
import { i18n, MAC, t } from './lib/i18n.svelte';
import { device } from './lib/device.svelte';

// Screen readers pick their voice by it.
document.documentElement.lang = i18n.lang;
window.addEventListener('languagechange', () => {
  i18n.device = navigator.language || 'en';
  document.documentElement.lang = i18n.lang;
});
if (IOS) document.documentElement.classList.add('ios');
else if (ANDROID) document.documentElement.classList.add('android');
else if (/Linux/.test(navigator.userAgent)) document.documentElement.classList.add('linux');

// The PiP window loads this page too: it gets its own small view, and none of the app's modules
// (loading the player would stop mpv).
const target = document.getElementById('app')!;
if (getCurrentWindow().label === 'pip') void import('./PipView.svelte').then((m) => mount(m.default, { target }));
else void start();

async function start() {
  if (ANDROID) {
    try {
      const result = await (await import('./lib/androidMigration')).androidMigration();
      if (result === 'reload') return location.reload();
      if (result === 'ready') {
        target.className = 'migration';
        target.textContent = t('Your settings and plugins are ready. Open the new Nightglass app to copy them.');
        return;
      }
    } catch {
      target.className = 'migration';
      target.textContent = t('Could not copy Nightglass data. Keep the previous app installed and try again.');
      const retry = document.createElement('button');
      retry.textContent = t('Retry');
      retry.onclick = () => location.reload();
      target.append(retry);
      retry.focus();
      return;
    }
  }
  if (MAC) {
    const { prepareKeychain } = await import('./lib/keychain');
    if (!(await prepareKeychain())) return getCurrentWindow().close();
  }
  await device.init();
  const { updater } = await import('./lib/updater.svelte');
  await updater.prepare();
  const app = await import('./App.svelte');
  mount(app.default, { target });
}
