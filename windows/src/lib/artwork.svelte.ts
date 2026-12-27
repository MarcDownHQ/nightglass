import { SvelteSet } from 'svelte/reactivity';

/** Pictures that did not load, asked for again once the server that failed may be back. */
class Artwork {
  private failed = new SvelteSet<string>();

  shows(url: string | null | undefined): url is string {
    return !!url && !this.failed.has(url);
  }

  fail(url: string) {
    this.failed.add(url);
  }

  retry() {
    this.failed.clear();
  }
}

export const artwork = new Artwork();

if (typeof document !== 'undefined') {
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) artwork.retry();
  });
  addEventListener('online', () => artwork.retry());
}
