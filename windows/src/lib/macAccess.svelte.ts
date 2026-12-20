import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { dateLocale, t } from './i18n.svelte';
import { trialEnd } from '../tv/access';

export interface MacState {
  channel: 'apple' | 'direct';
  access: 'available' | 'trial' | 'expired' | 'owned';
  ends: number;
  price?: string;
  canTrial?: boolean;
  busy: boolean;
  status: 'ready' | 'missing' | 'pending' | 'error' | 'invalid' | 'storage' | 'checkout';
}

type Operation = 'status' | 'buy' | 'restore' | 'activate' | 'trial';

export class MacAccess {
  private registering = $state(false);
  private operation: Operation = 'status';
  private listening = false;
  state = $state<MacState>();
  open = $state(false);
  sending = $state(false);
  failed = $state(false);
  busy = $derived(this.registering || this.sending || !!this.state?.busy);

  get label() {
    const s = this.state;
    if (!s || s.status === 'storage') return t('Playback access');
    if (s.access === 'owned') return t('Playback unlocked');
    if (s.access === 'expired') return t('Your 7-day trial has ended');
    if (s.access === 'trial') return t('Your trial ends {date}', { date: trialEnd(s.ends, dateLocale()) });
    return t('Watch free for 7 days');
  }

  update(next: MacState) {
    const previous = this.state?.access;
    this.state = next;
    this.failed = this.sending = false;
    if (next.access === previous) return;
    if (!previous && (next.access === 'owned' || next.access === 'trial')) this.open = false;
    if (!previous && next.channel === 'apple') return;
    if (next.access === 'available' || next.access === 'expired') this.open = true;
    else if (previous) this.open = false;
  }

  async retry(key: string) {
    if (this.operation === 'activate' && key) return this.run('activate', key);
    if (this.operation === 'trial' && this.state?.channel === 'direct') return this.run('trial');
    return this.init();
  }

  async run(operation: Operation, key?: string) {
    if (this.busy) return;
    this.operation = operation;
    this.sending = true;
    try {
      if (!(await invoke<boolean>('mac_access', { operation, key }))) this.sending = false;
    } catch {
      this.sending = false;
      this.failed = this.open = true;
    }
  }

  async init() {
    if (this.registering) return;
    if (!this.listening) {
      this.registering = true;
      let remove;
      try {
        remove = await listen<MacState>('mac-access', ({ payload }) => this.update(payload));
        await listen('mac-locked', () => { this.open = true; });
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

export const mac = new MacAccess();
