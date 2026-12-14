import { expect, it } from 'vitest';
import { library } from './library.svelte';

it('removing a title from Continue watching preserves its progress until it is played again', () => {
  const film = { kind: 'movie', id: 'm' } as const;
  library.record('m', film, 180, 600, true);
  expect(library.continuing).toHaveLength(1);
  library.dismiss('m');
  expect(library.continuing).toEqual([]);
  expect(library.startAt('m')).toBe(180);
  library.record('m', film, 210, 600, true);
  expect(library.continuing).toEqual([]);
  library.resumed('m');
  expect(library.continuing).toHaveLength(1);
});
