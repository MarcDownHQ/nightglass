import { afterAll, expect, it, vi } from 'vitest';

const page = Object.assign(new EventTarget(), { hidden: false });
const view = new EventTarget();
vi.stubGlobal('document', page);
vi.stubGlobal('addEventListener', view.addEventListener.bind(view));
const { artwork } = await import('./artwork.svelte');

afterAll(() => vi.unstubAllGlobals());

it('drops a picture that failed, then asks for it again once the app, the network or the source is back', () => {
  const url = 'https://art.example/film.jpg';
  expect(artwork.shows(url)).toBe(true);
  expect(artwork.shows(null)).toBe(false);
  const returned = () => page.dispatchEvent(new Event('visibilitychange'));
  for (const back of [() => view.dispatchEvent(new Event('online')), returned, () => artwork.retry()]) {
    artwork.fail(url);
    expect(artwork.shows(url)).toBe(false);
    back();
    expect(artwork.shows(url)).toBe(true);
  }
  artwork.fail(url);
  page.hidden = true;
  returned();
  expect(artwork.shows(url)).toBe(false);
});
