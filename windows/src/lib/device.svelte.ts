import { ANDROID, IOS, MOBILE } from './platform';
import { invoke } from '@tauri-apps/api/core';
import { prefs } from './prefs';
import { followVideo } from './video.svelte';

/** The interface the app shows: windows and a mouse, a touch screen held in one hand, or a television and its remote. */
export type Form = 'desktop' | 'phone' | 'tv';
export type FormChoice = 'auto' | Form;

interface Insets {
  top: number;
  right: number;
  bottom: number;
  left: number;
  keyboard: number;
  typing?: boolean;
}

const EXIT_WINDOW = 3000;
class Device {
  playStore = $state(false);
  exitPending = $state(false);
  /** The system's own keyboard is on the screen. */
  keyboard = $state(false);
  /** How much larger than usual iOS writes the page. */
  textScale = $state(1);
  private exitDeadline = 0;
  private exitTimer?: ReturnType<typeof setTimeout>;

  /** What the hardware is, as far as the app can tell. */
  detected = $state<Form>(MOBILE ? 'phone' : 'desktop');
  /** The user's own pick in Settings: a box Android takes for a tablet, a computer plugged into a television. */
  choice = $state<FormChoice>(prefs.json('interface', 'auto'));
  form = $derived<Form>(this.choice === 'auto' ? this.detected : this.choice);
  /** The interfaces that can be used on this device. */
  get forms(): Form[] {
    // A remote-only device would have no way back from the touch interface.
    if (IOS) return ['phone'];
    if (!ANDROID) return ['desktop', 'tv'];
    return this.detected === 'tv' ? ['tv'] : ['phone', 'tv'];
  }

  /** Closes what is open on Back and says so; false when nothing was open. Set by the interface shown. */
  onBack: (() => boolean) | null = null;

  /** Before the first paint: the page must not flash the wrong interface. */
  async init() {
    if (ANDROID) {
      const page = window as unknown as { __ngInsets?: (i: Insets) => void; __ngBack?: () => 'page' | 'exit' | 'leave' };
      page.__ngInsets = (i) => this.applyInsets(i);
      page.__ngBack = () => (this.back() ? 'page' : this.onBack ? 'exit' : 'leave');
      try {
        const d = await invoke<{ tv: boolean; play?: boolean; insets: Insets | null }>('device');
        this.playStore = d.play === true;
        this.detected = d.tv ? 'tv' : 'phone';
        if (d.insets) this.applyInsets(d.insets);
      } catch (e) {
        console.warn(`device: ${e}`);
      }
    }
    if (IOS) await this.followIos();
    if (!this.forms.includes(this.form)) this.choice = 'auto';
    this.mark();
  }

  private async followIos() {
    const page = window as unknown as { __ngBack?: () => void; __ngKeyboard?: (height: number) => void; __ngTextScale?: (scale: number) => void };
    page.__ngBack = () => void this.onBack?.();
    page.__ngKeyboard = (height) => this.keyboardMoved(height);
    page.__ngTextScale = (scale) => this.scaleText(scale);
    try {
      const { textScale } = await invoke<{ textScale?: number }>('device');
      if (textScale) this.scaleText(textScale);
    } catch (e) {
      console.warn(`device: ${e}`);
    }
  }

  private scaleText(scale: number) {
    this.textScale = scale;
    document.documentElement.style.setProperty('-webkit-text-size-adjust', `${Math.round(scale * 100)}%`);
  }

  private keyboardMoved(height: number) {
    this.keyboard = height > 0;
    const { style } = document.documentElement;
    style.setProperty('--inset-keyboard', `${Math.round(height)}px`);
    // It covers the home indicator, whose room is measured from its top.
    if (this.keyboard) style.setProperty('--inset-bottom', '0px');
    else style.removeProperty('--inset-bottom');
    followVideo();
    if (this.keyboard) document.activeElement?.scrollIntoView({ block: 'nearest' });
  }

  set(choice: FormChoice) {
    this.cancelExit();
    this.choice = choice;
    prefs.setJson('interface', choice);
    this.mark();
  }

  cancelExit() {
    clearTimeout(this.exitTimer);
    this.exitPending = false;
  }

  back(): boolean {
    if (!this.onBack) return !window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    if (this.onBack()) {
      this.cancelExit();
      return true;
    }
    const now = performance.now();
    if (this.exitPending && now < this.exitDeadline) {
      this.cancelExit();
      return false;
    }
    this.cancelExit();
    this.exitDeadline = now + EXIT_WINDOW;
    this.exitPending = true;
    this.exitTimer = setTimeout(() => this.cancelExit(), EXIT_WINDOW);
    return true;
  }

  /** The phone's full-screen player: system bars hidden, the screen turned to landscape. */
  immersive(on: boolean, landscape = on) {
    if (MOBILE) void invoke('immersive', { on, landscape }).catch((e) => console.warn(`immersive: ${e}`));
  }

  private mark() {
    const root = document.documentElement;
    for (const f of ['desktop', 'phone', 'tv']) root.classList.toggle(`form-${f}`, f === this.form);
  }

  /** Android's own keyboard, for the text field holding the focus. A box can have none. */
  showKeyboard() {
    if (ANDROID) void invoke('show_keyboard').catch((e) => console.warn(`keyboard: ${e}`));
  }

  private applyInsets(i: Insets) {
    this.keyboard = i.typing ?? i.keyboard > 0;
    const style = document.documentElement.style;
    for (const side of ['top', 'right', 'bottom', 'left', 'keyboard'] as const) style.setProperty(`--inset-${side}`, `${Math.round(i[side])}px`);
    // They come after the rotation: the mini player moves without being resized.
    followVideo();
  }
}

export const device = new Device();
