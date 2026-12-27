import type { Prompt } from './models';

/**
 * A plugin waiting for the user when something was started: the prompt stays on screen, asked again every `retryIn`
 * seconds or on Retry, until the playback starts, fails otherwise, is cancelled, or something else is started.
 */
class PlayPrompt {
  /** What was started: a channel, a movie, an episode or a replay. */
  key = $state<string | null>(null);
  title = $state('');
  prompt = $state<Prompt | null>(null);
  busy = $state(false);
  /** The title of what was started, once its address is slow to come. */
  waiting = $state<string | null>(null);
  private slow: ReturnType<typeof setTimeout> | undefined;
  /** The source `key` comes from. */
  private source: string | null = null;
  private again: (() => Promise<unknown>) | null = null;
  /** Whether `key` is still to open, when the app started it by itself: for the host it follows. */
  private asker = $state.raw<(() => boolean) | null>(null);
  /** Bumped on cancel: an answer started before then comes too late. */
  private generation = 0;

  get request() { return this.generation; }

  /** `key` was not started by the user. */
  get automatic() { return this.asker !== null; }

  /** `key` was started for something that is over. */
  get lapsed() { return this.asker !== null && !this.asker(); }

  /** `key` is being started: a prompt for something else is dropped. What `wanted` checks once the answer is in. */
  starting(key: string, source: string, title: string, asker: (() => boolean) | null = null): number {
    // A new selection supersedes pending lookups even before a prompt appears. A prompt retry keeps its token.
    if (!this.prompt || this.key !== key) this.cancel();
    this.key = key;
    this.source = source;
    this.asker = asker;
    if (!this.prompt) {
      clearTimeout(this.slow);
      this.slow = setTimeout(() => (this.waiting = title), 500);
    }
    return this.generation;
  }

  /** Whether an answer started at `token` still matters: nothing was cancelled or started elsewhere since. */
  wanted(token: number): boolean {
    return token === this.generation;
  }

  show(key: string, title: string, prompt: Prompt, again: () => Promise<unknown>) {
    this.key = key;
    this.title = title;
    this.prompt = prompt;
    this.again = again;
    this.arrived();
  }

  private arrived() {
    clearTimeout(this.slow);
    this.waiting = null;
  }

  /** `key` played, or failed for another reason. */
  done(key: string) {
    if (this.key === key) this.clear();
  }

  cancel() {
    this.generation++;
    this.clear();
  }

  /** Called when what was started is given up with nothing in its place. */
  onDismiss: (() => void) | null = null;

  dismiss() {
    this.cancel();
    this.onDismiss?.();
  }

  /** `source` is gone or changed: what was asked of it must not start. */
  cancelFrom(source: string) {
    if (this.key && this.source === source) this.dismiss();
  }

  async retry() {
    const again = this.again;
    if (!again || this.busy) return;
    const token = this.generation;
    this.busy = true;
    try {
      await again();
    } finally {
      if (this.wanted(token)) this.busy = false;
    }
  }

  private clear() {
    this.arrived();
    this.key = null;
    this.prompt = null;
    this.again = null;
    this.asker = null;
    this.busy = false;
  }
}

export const playPrompt = new PlayPrompt();
