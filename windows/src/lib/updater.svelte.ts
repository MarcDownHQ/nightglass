import { Channel, invoke } from '@tauri-apps/api/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { ANDROID, t } from './i18n.svelte';

interface Offer {
  version: string;
}

/**
 * New versions are offered, never forced: a check at launch, then a button in the title bar or the settings.
 * On Windows the NSIS installer closes the app and starts the new version; macOS and Linux relaunch once it is in place.
 * On Android only a sideloaded APK is offered updates, and the system installer takes over once it is downloaded.
 */
class Updater {
  available = $state<Offer | null>(null);
  /** Download progress, 0…1, while installing. */
  progress = $state<number | null>(null);
  error = $state<string | null>(null);
  #desktop: Update | null = null;

  async check() {
    // Dev builds have no release to compare with.
    if (import.meta.env.DEV) return;
    try {
      if (ANDROID) this.available = await invoke<Offer | null>('apk_update_check');
      else {
        this.#desktop = await check();
        this.available = this.#desktop && { version: this.#desktop.version };
      }
    } catch (e) {
      // Offline, or no release published yet: try again next launch.
      console.warn(`update check: ${e}`);
    }
  }

  async install() {
    const offer = this.available;
    if (!offer || this.progress !== null) return;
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
