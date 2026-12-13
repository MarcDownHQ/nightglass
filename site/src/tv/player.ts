import { clock } from './screen';

const ARCHIVE = 3 * 24 * 3600 * 1000;
const listeners = new Set<() => void>();

let channel = 1;
let behind = 0;
let pausedAt: number | null = null;
let recordingSince: number | null = null;

function emit() {
  for (const listener of listeners) listener();
}

export const player = {
  get channel() {
    return channel;
  },
  get paused() {
    return pausedAt !== null || clock.frozen;
  },
  get recordingSince() {
    return recordingSince;
  },
  position(): number {
    return pausedAt ?? clock.now() - behind;
  },
  behind(): number {
    return clock.now() - this.position();
  },
  tune(n: number, at?: number) {
    channel = n;
    pausedAt = null;
    behind = at === undefined ? 0 : Math.max(0, clock.now() - at);
    emit();
  },
  toggle() {
    if (clock.frozen) {
      clock.run();
    } else if (pausedAt === null) {
      pausedAt = this.position();
    } else {
      behind = clock.now() - pausedAt;
      pausedAt = null;
    }
    emit();
  },
  rewind(seconds: number) {
    if (pausedAt === null) behind = Math.min(behind + seconds * 1000, ARCHIVE);
    else pausedAt -= seconds * 1000;
    emit();
  },
  live() {
    behind = 0;
    pausedAt = null;
    emit();
  },
  record() {
    recordingSince = recordingSince === null ? Date.now() : null;
    emit();
  },
  subscribe(listener: () => void) {
    listeners.add(listener);
  },
};
