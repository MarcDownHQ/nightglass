import type { LiveItem, SeriesItem } from './models';

export type Section = 'home' | 'live' | 'guide' | 'movies' | 'series' | 'sources';

/** The screens of the title bar, in order: Ctrl+1…6 picks them. */
export const SECTIONS: { id: Section; title: string }[] = [
  { id: 'home', title: 'Home' },
  { id: 'live', title: 'Live' },
  { id: 'guide', title: 'Guide' },
  { id: 'movies', title: 'Movies' },
  { id: 'series', title: 'Series' },
  { id: 'sources', title: 'Sources' },
];

class Nav {
  section = $state<Section>('live');
  /** The search palette is open. */
  searching = $state(false);
  /** A channel picked in the guide or the search, for the Live screen to select and tune. */
  focusChannel = $state<string | null>(null);
  /** A channel to scroll to and mark in the Guide screen. */
  guideStart = $state<number | null>(null);
  guideChannel = $state<string | null>(null);
  /** The series whose page is open in the Series screen. */
  openSeries = $state<SeriesItem | null>(null);
}

export const nav = new Nav();

/** Typing a channel number shows big digits, then tunes after a pause. */
class Dial {
  digits = $state('');
  choice = $state.raw<{ number: number; tune: (item: LiveItem) => void } | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  cancel() {
    clearTimeout(this.timer);
    this.digits = '';
    this.choice = null;
  }

  type(digit: string, tune: (n: number) => void) {
    this.digits = (this.digits + digit).slice(-4);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      const n = Number(this.digits);
      this.digits = '';
      if (n) tune(n);
    }, 1100);
  }
}

export const dial = new Dial();

/** Keys typed into a field belong to the field, not to the screen's shortcuts. */
export function typing(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable);
}

const control = (target: EventTarget | null) => (target as Element | null)?.closest?.('button, a[href], summary, [role=button]') ?? null;
let clicked: Element | null = null;
if (typeof document !== 'undefined') {
  document.addEventListener('pointerdown', (e) => (clicked = control(e.target)), true);
  document.addEventListener('focusin', (e) => {
    if (control(e.target) !== clicked) clicked = null;
  }, true);
}

/**
 * Enter or Space on a button reached with the keyboard presses that button. A click only leaves the focus behind:
 * the same keys are then still the screen's shortcuts.
 */
export function pressing(e: KeyboardEvent): boolean {
  if (e.key !== 'Enter' && e.key !== ' ') return false;
  const on = control(e.target);
  return !!on && on !== clicked;
}
