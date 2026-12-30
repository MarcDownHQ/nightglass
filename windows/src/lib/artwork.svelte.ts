import { listen } from '@tauri-apps/api/event';
import { SvelteSet } from 'svelte/reactivity';

type Internals = { convertFileSrc?: (path: string, protocol: string) => string };

const internals = (globalThis as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** Pictures that did not load, asked for again once the server that failed may be back. */
class Artwork {
  private failed = new SvelteSet<string>();

  /** Where the page gets the picture at `url`: from the app, which keeps those it had and asks its server for few at a time. */
  src(url: string): string;
  src(url: string | null | undefined): string | undefined;
  src(url: string | null | undefined) {
    if (!url) return undefined;
    return (/^https?:/i.test(url) && internals?.convertFileSrc?.(url, 'artwork')) || url;
  }

  shows(url: string | null | undefined): url is string {
    return !!url && !this.failed.has(url);
  }

  fail(url: string) {
    this.failed.add(url);
  }

  /** One that took too long is there after all. */
  arrived(url: string) {
    this.failed.delete(url);
  }

  retry() {
    this.failed.clear();
  }
}

export const artwork = new Artwork();

if (internals?.convertFileSrc) void listen<string>('artwork', ({ payload }) => artwork.arrived(payload));

if (typeof document !== 'undefined') {
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) artwork.retry();
  });
  addEventListener('online', () => artwork.retry());
}
