import { afterAll, expect, it, vi } from 'vitest';

const page = Object.assign(new EventTarget(), { hidden: false });
const view = new EventTarget();
vi.stubGlobal('__TAURI_INTERNALS__', { convertFileSrc: (path: string, protocol: string) => `${protocol}://localhost/${encodeURIComponent(path)}` });
const listen = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.stubGlobal('document', page);
vi.stubGlobal('addEventListener', view.addEventListener.bind(view));
const { artwork } = await import('./artwork.svelte');
const [name, late] = listen.mock.calls[0];

afterAll(() => vi.unstubAllGlobals());

it('gets pictures of the web through the app, and shows one that arrives late', () => {
  expect(artwork.src('https://art.example/a b.png?x=1')).toBe('artwork://localhost/https%3A%2F%2Fart.example%2Fa%20b.png%3Fx%3D1');
  expect(artwork.src('data:image/png;base64,AA==')).toBe('data:image/png;base64,AA==');
  expect(artwork.src(null)).toBeUndefined();
  const url = 'https://art.example/slow.png';
  artwork.fail(url);
  expect(name).toBe('artwork');
  late({ payload: url });
  expect(artwork.shows(url)).toBe(true);
});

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
