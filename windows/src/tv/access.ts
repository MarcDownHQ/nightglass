export interface Access {
  access: 'available' | 'trial' | 'expired' | 'owned';
  ends: number;
  price?: string;
  status: 'checking' | 'ready' | 'unavailable' | 'pending' | 'buying' | 'error';
  /** What the store itself last said, whatever the licence service answers. */
  store?: Access['status'] | null;
}

export function fromStore(next: Access): Access {
  return { ...next, status: next.store ?? next.status };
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
  private watchdog?: ReturnType<typeof setTimeout>;
  private attempt = 0;
  private active = false;

  constructor(
    private readonly query: (operation: 'restore' | 'status') => void,
    private readonly timeout: () => void,
  ) {}

  private watch() {
    if (this.watchdog !== undefined) return;
    this.watchdog = setTimeout(() => {
      this.watchdog = setTimeout(() => {
        this.stop();
        this.timeout();
      }, 15000);
      this.query('status');
    }, 15000);
  }

  private cancelWatch() {
    clearTimeout(this.watchdog);
    this.watchdog = undefined;
  }

  start() {
    this.stop();
    this.active = true;
    this.attempt = 0;
    this.watch();
    this.query('restore');
  }

  stop() {
    this.active = false;
    this.cancelWatch();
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
      this.watch();
      return 'checking';
    }
    this.cancelWatch();
    if (this.timer !== undefined) return 'waiting';
    const delay = retrySeconds[this.attempt];
    if (!delay) {
      this.stop();
      return 'finished';
    }
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.attempt++;
      this.watch();
      this.query('restore');
    }, delay * 1000);
    return 'waiting';
  }
}

export function trialEnd(ends: number, locale: string) {
  return new Date(ends).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
}
