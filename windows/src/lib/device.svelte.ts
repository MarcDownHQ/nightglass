import { invoke } from '@tauri-apps/api/core';
import { prefs } from './prefs';

/** The interface the app shows: windows and a mouse, a touch screen held in one hand, or a television and its remote. */
export type Form = 'desktop' | 'phone' | 'tv';
export type FormChoice = 'auto' | Form;

interface Insets {
  top: number;
  right: number;
  bottom: number;
  left: number;
  keyboard: number;
}

const ANDROID = typeof navigator !== 'undefined' && navigator.userAgent.includes('Android');

class Device {
  /** What the hardware is, as far as the app can tell. */
  detected = $state<Form>(ANDROID ? 'phone' : 'desktop');
  /** The user's own pick in Settings: a box Android takes for a tablet, a computer plugged into a television. */
  choice = $state<FormChoice>(prefs.json('interface', 'auto'));
  form = $derived<Form>(this.choice === 'auto' ? this.detected : this.choice);
  /** The interfaces that can be used on this device. */
  get forms(): Form[] {
    // A remote-only device would have no way back from the touch interface.
    if (!ANDROID) return ['desktop', 'tv'];
    return this.detected === 'tv' ? ['tv'] : ['phone', 'tv'];
  }

  /** Closes what is open on Back and says so; false when nothing was open. Set by the interface shown. */
  onBack: (() => boolean) | null = null;

  /** Before the first paint: the page must not flash the wrong interface. */
  async init() {
    if (ANDROID) {
      const page = window as unknown as { __ngInsets?: (i: Insets) => void; __ngBack?: () => 'page' | 'leave' };
      page.__ngInsets = (i) => this.applyInsets(i);
      page.__ngBack = () => (this.back() ? 'page' : 'leave');
      try {
        const d = await invoke<{ tv: boolean; insets: Insets | null }>('device');
        this.detected = d.tv ? 'tv' : 'phone';
        if (d.insets) this.applyInsets(d.insets);
      } catch (e) {
        console.warn(`device: ${e}`);
      }
    }
    if (!this.forms.includes(this.form)) this.choice = 'auto';
    this.mark();
  }

  set(choice: FormChoice) {
    this.choice = choice;
    prefs.setJson('interface', choice);
    this.mark();
  }

  /** Android's Back: the interface closes something, or the app is left. */
  back(): boolean {
    if (this.onBack) return this.onBack();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    return true;
  }

  /** The phone's full-screen player: system bars hidden, the screen turned to landscape. */
  immersive(on: boolean, landscape = on) {
    if (ANDROID) void invoke('immersive', { on, landscape }).catch((e) => console.warn(`immersive: ${e}`));
  }

  private mark() {
    const root = document.documentElement;
    for (const f of ['desktop', 'phone', 'tv']) root.classList.toggle(`form-${f}`, f === this.form);
  }

  private applyInsets(i: Insets) {
    const style = document.documentElement.style;
    for (const side of ['top', 'right', 'bottom', 'left', 'keyboard'] as const) style.setProperty(`--inset-${side}`, `${Math.round(i[side])}px`);
  }
}

export const device = new Device();
