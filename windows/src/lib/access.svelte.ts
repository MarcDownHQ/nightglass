import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { dateLocale, t } from './i18n.svelte';
import { trialEnd } from '../tv/access';

export interface AccessState {
  channel: 'apple' | 'direct' | 'play';
  access: 'available' | 'trial' | 'expired' | 'owned';
  ends: number;
  price?: string | null;
  canTrial?: boolean;
  busy: boolean;
  status: 'ready' | 'missing' | 'pending' | 'error' | 'invalid' | 'checkout' | 'checking' | 'unavailable' | 'buying';
  /** A code to approve from a device that already has a licence. */
  pairing?: { code: string; url: string; expires: number } | null;
  /** The licence key of a store purchase, once asked for. */
  key?: string | null;
  /** The host that sells and activates licences. */
  site: string;
}

export type AccessOperation = 'status' | 'buy' | 'restore' | 'activate' | 'trial' | 'pair' | 'cancel' | 'share';

export class PlaybackAccess {
  private registering = false;
  private operation: AccessOperation = 'status';
  private listening = false;
  /** Absent in a build made without the paywall. */
  state = $state<AccessState>();
  open = $state(false);
  sending = $state(false);
  failed = $state(false);
  busy = $derived(this.sending || !!this.state?.busy);

  /** Nothing plays until the trial starts or a licence is there. */
  get barred(): boolean {
    return !!this.state && this.state.access !== 'owned' && this.state.access !== 'trial';
  }

  get label() {
    const s = this.state;
    if (!s) return t('Playback access');
    if (s.access === 'owned') return t('Playback unlocked');
    if (s.access === 'expired') return t('Your 7-day trial has ended');
    if (s.access === 'trial') return t('Your trial ends {date}', { date: trialEnd(s.ends, dateLocale()) });
    return t('Watch free for 7 days');
  }

  update(next: AccessState) {
    const previous = this.state?.access;
    this.state = next;
    this.failed = false;
    if (next.access === previous) return;
    if (!previous && (next.access === 'owned' || next.access === 'trial')) this.open = false;
    if (!previous && next.channel === 'apple') return;
    if (next.access === 'available' || next.access === 'expired') this.open = true;
    else if (previous) this.open = false;
  }

  retry(key: string) {
    if (this.operation === 'activate' && !key) return this.run('status');
    return this.run(this.operation, this.operation === 'activate' ? key : undefined);
  }

  async run(operation: AccessOperation, value?: string) {
    if (this.sending) return;
    this.operation = operation;
    this.sending = true;
    try {
      const next = await invoke<AccessState | null>('access', { operation, value });
      if (next) this.update(next);
    } catch {
      this.failed = this.open = true;
    } finally {
      this.sending = false;
    }
  }

  async init() {
    if (this.registering) return;
    if (!this.listening) {
      this.registering = true;
      let remove;
      try {
        remove = await listen<AccessState>('access', ({ payload }) => this.update(payload));
        await listen('access-locked', () => { this.open = true; });
        addEventListener('ng-access-prompt', () => { this.open = true; });
        this.listening = true;
      } catch {
        remove?.();
        this.failed = this.open = true;
        return;
      } finally {
        this.registering = false;
      }
    }
    await this.run('status');
  }
}

export const playback = new PlaybackAccess();
