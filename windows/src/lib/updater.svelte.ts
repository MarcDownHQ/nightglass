import { Channel, invoke } from '@tauri-apps/api/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { ANDROID, t } from './i18n.svelte';

interface Offer {
  version: string;
}

/**
 * New versions are offered, never forced: check at launch or from Settings.
 * On Windows the NSIS installer closes the app and starts the new version; macOS and Linux relaunch once it is in place.
 * On Android only a sideloaded APK is offered updates, and the system installer takes over once it is downloaded.
 */
class Updater {
  available = $state<Offer | null>(null);
  /** Download progress, 0…1, while installing. */
  progress = $state<number | null>(null);
  error = $state<string | null>(null);
  #desktop: Update | null = null;

  state = $state<'idle' | 'checking' | 'checked' | 'failed' | 'unsupported'>('idle');

  get canCheck() {
    return !import.meta.env.DEV && this.state !== 'unsupported';
  }

  get busy() {
    return this.state === 'checking' || this.progress !== null;
  }

  get status() {
    if (this.state === 'checking') return t('Checking for updates…');
    if (this.state === 'failed') return t('Could not check for updates. Try again.');
    if (this.available) return t('Update {version}', { version: this.available.version });
    if (this.state === 'checked') return t('{name} is up to date.', { name: 'Nightglass' });
    return '';
  }

  async prepare() {
    if (ANDROID || import.meta.env.DEV) return;
    if (!(await invoke<boolean>('app_updates_enabled').catch(() => false))) {
      this.available = null;
      this.state = 'unsupported';
    }
  }

  async check(source: 'launch' | 'manual' = 'manual') {
    if (!this.canCheck || this.busy) return;
    this.state = 'checking';
    this.error = null;
    try {
      if (ANDROID) {
        const result = await invoke<{ offer: Offer | null } | null>('apk_update_check', { startup: source === 'launch' });
        this.available = result?.offer ?? null;
        if (!result) {
          this.state = 'unsupported';
          return;
        }
      } else {
        const previous = this.#desktop;
        this.#desktop = await check({ timeout: 30_000 });
        this.available = this.#desktop && { version: this.#desktop.version };
        if (previous && previous !== this.#desktop) await previous.close().catch(() => {});
      }
      this.state = 'checked';
    } catch {
      this.state = 'failed';
    }
  }

  async install() {
    const offer = this.available;
    if (!this.canCheck || !offer || this.busy) return;
    this.error = null;
    this.progress = 0;
    try {
      if (ANDROID) await this.#android(offer);
      else await this.#install();
    } catch (e) {
      this.error = message(String(e));
      this.progress = null;
    }
  }

  async #install() {
    const update = this.#desktop;
    if (!update) return;
    let total = 0;
    let received = 0;
    await update.downloadAndInstall((e) => {
      if (e.event === 'Started') total = e.data.contentLength ?? 0;
      else if (e.event === 'Progress') {
        received += e.data.chunkLength;
        this.progress = total ? received / total : 0;
      }
    });
    await invoke('relaunch');
  }

  async #android(offer: Offer) {
    const onProgress = new Channel<number>();
    onProgress.onmessage = (p) => (this.progress = p);
    await invoke('apk_update_install', { offer, onProgress });
    this.progress = null;
  }
}

function message(error: string) {
  if (error.includes('install-permission')) return t('Allow Nightglass to install apps in the screen that opened, then try again.');
  if (error.includes('install-blocked')) return t('This device does not let Nightglass install apps.');
  return error;
}

export const updater = new Updater();
