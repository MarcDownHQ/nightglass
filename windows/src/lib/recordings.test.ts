import { afterEach, expect, it } from 'vitest';
import { i18n } from './i18n.svelte';
import { recordingInfo } from './recordings';

afterEach(() => i18n.set('en'));

it('reads the channel and the time from the file name, on any path', () => {
  i18n.set('fr');
  expect(recordingInfo('/home/me/Videos/Arena 1 HD 2026-12-24 21h03.ts')).toEqual({ title: 'Arena 1', when: 'Jeu. 24 déc. · 21:03' });
  expect(recordingInfo('C:\\Videos\\FR - City One 2026-12-24 08h30.ts').when).toBe('Jeu. 24 déc. · 08:30');
});

it('keeps a name it does not recognize', () => {
  expect(recordingInfo('/tmp/holiday.ts')).toEqual({ title: 'holiday', when: '' });
});
