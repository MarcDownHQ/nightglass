import { Film } from './film';
import { drawChannel } from './scenes';
import type { Lang } from './schedule';

export interface Feed {
  channel: number;
  ms: number;
}

const still = matchMedia('(prefers-reduced-motion: reduce)');
let frozenAt: number | null = still.matches ? Date.now() : null;

export const clock = {
  now: () => frozenAt ?? Date.now(),
  get frozen() {
    return frozenAt !== null;
  },
  run() {
    frozenAt = null;
  },
};

export let lang: Lang = document.documentElement.lang === 'fr' ? 'fr' : 'en';

export function setLanguage(next: Lang) {
  lang = next;
}

const screens = new Set<Screen>();
const CUT = 200;

export class Screen {
  private ctx: CanvasRenderingContext2D;
  private film = new Film();
  private visible = false;
  private shown = 0;
  private cutAt = -CUT;
  active = true;

  constructor(
    private canvas: HTMLCanvasElement,
    private feed: () => Feed | null,
    watch: Element = canvas,
  ) {
    this.ctx = canvas.getContext('2d', { alpha: false })!;
    new IntersectionObserver(([entry]) => (this.visible = entry.isIntersecting)).observe(watch);
    screens.add(this);
  }

  suspend() {
    this.film.pause();
  }

  draw(now: number) {
    if (!this.visible || !this.active || document.hidden) {
      this.film.pause();
      return;
    }
    const { canvas, ctx } = this;
    const ratio = Math.min(devicePixelRatio || 1, 2, 1920 / Math.max(canvas.clientWidth, 1));
    const w = Math.round(canvas.clientWidth * ratio);
    const h = Math.round(canvas.clientHeight * ratio);
    if (!w || !h) return;
    const resized = canvas.width !== w || canvas.height !== h;
    if (resized) {
      canvas.width = w;
      canvas.height = h;
    }
    const feed = this.feed();
    if (!feed) {
      this.film.pause();
      this.shown = 0;
      ctx.fillStyle = '#000';
      ctx.fillRect(0, 0, w, h);
      return;
    }
    const changed = feed.channel !== this.shown;
    if (changed) {
      this.film.pause();
      if (this.shown && !clock.frozen) this.cutAt = now;
      this.shown = feed.channel;
    }
    const frame = this.film.frame(feed.channel, feed.ms / 1000);
    if (frame === null && !changed && !resized) return;
    drawChannel(ctx, feed.channel, w, h, feed.ms, lang, frame ?? undefined);
    const cut = 1 - (now - this.cutAt) / CUT;
    if (cut > 0) {
      ctx.fillStyle = `rgba(0,0,0,${cut})`;
      ctx.fillRect(0, 0, w, h);
    }
  }
}

let last = 0;
function tick(now: number) {
  requestAnimationFrame(tick);
  if (now - last < (clock.frozen ? 240 : 30)) return;
  last = now;
  for (const screen of screens) screen.draw(now);
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden) for (const screen of screens) screen.suspend();
});
requestAnimationFrame(tick);
document.fonts.ready.then(() => (last = 0));
