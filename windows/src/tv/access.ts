export interface Access {
  access: 'available' | 'trial' | 'expired' | 'owned';
  ends: number;
  price?: string;
  status: 'checking' | 'ready' | 'unavailable' | 'pending' | 'buying' | 'error';
}

export type Operation = 'status' | 'trial' | 'buy' | 'restore';

export function offerVisible(next: Access, previous: Access | undefined, open: boolean) {
  if (!previous && open) return true;
  if (next.access === 'owned') return open && previous?.access === 'owned';
  if (next.access === 'trial') return open && previous?.access === 'trial';
  return open || previous?.access !== next.access;
}

const retrySeconds = [3, 7, 15, 30, 60, 90, 120, 120, 120];

export class RestoreChecks {
  private timer?: ReturnType<typeof setTimeout>;
  private attempt = 0;
  private active = false;

  constructor(private readonly query: () => void) {}

  start() {
    this.stop();
    this.active = true;
    this.attempt = 0;
    this.query();
  }

  stop() {
    this.active = false;
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  observe(next: Access) {
    if (!this.active) return 'idle';
    if (next.access === 'owned' || next.status === 'pending' || next.status === 'buying' || next.status === 'error') {
      this.stop();
      return 'idle';
    }
    if (next.status === 'checking') {
      clearTimeout(this.timer);
      this.timer = undefined;
      return 'checking';
    }
    if (this.timer !== undefined) return 'waiting';
    const delay = retrySeconds[this.attempt];
    if (!delay) return 'finished';
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.attempt++;
      this.query();
    }, delay * 1000);
    return 'waiting';
  }
}

export function trialEnd(ends: number, locale: string) {
  return new Date(ends).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
}
