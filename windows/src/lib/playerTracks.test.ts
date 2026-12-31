import { afterEach, describe, expect, it, vi } from 'vitest';
import { pairIds, pickedPair, type Track } from './tracks';
import type { Media } from './handoff';
import type { Catalog, Episode, MovieItem, SeriesItem } from './models';

const { invoke, listen } = vi.hoisted(() => ({
  invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null),
  listen: vi.fn(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true }) }));

import { player } from './player.svelte';
import { library } from './library.svelte';
import { store } from './store.svelte';

const receive = listen.mock.calls.find(([name]) => name === 'mpv')![1];
const report = (value: Track[]) => receive({ payload: { event: 'property', name: 'track-list', value } });
const video: Track[] = [
  { type: 'video', id: 1, 'demux-h': 720, selected: true },
  { type: 'video', id: 2, 'demux-h': 1080, selected: true },
];
const selected = () => player.qualityOptions.filter((option) => option.selected).map((option) => option.id);

afterEach(() => {
  player.stop();
  library.videoHeight = null;
  invoke.mockReset();
});

describe('Video quality', () => {
  it('starts on Auto even when Media3 selects several adaptive variants, and can clear a manual choice', () => {
    player.play({ id: 'live', live: true, url: 'test:live', title: 'Live', subtitle: '' });
    report(video);
    expect(selected()).toEqual(['auto']);
    expect(player.qualityOptions.map((option) => option.name)).toEqual(['Auto', '1080p', '720p']);
    player.selectQuality(1);
    expect(selected()).toEqual([1]);
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'vid', value: '1' });
    player.selectQuality('auto');
    expect(selected()).toEqual(['auto']);
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'vid', value: 'auto' });
    expect(library.videoHeight).toBeNull();
    report(video);
    expect(selected()).toEqual(['auto']);
  });

  it('ignores a track of the channel before', () => {
    player.play({ id: 'live', live: true, url: 'test:live', title: 'Live', subtitle: '' });
    report([{ type: 'audio', id: 1, lang: 'fre', selected: true }, { type: 'sub', id: 1, lang: 'fre', selected: false }, { type: 'sub', id: 3, lang: 'eng', selected: false }]);
    library.setAudioLang('fre');
    invoke.mockClear();
    player.selectTrack('audio', 3);
    player.selectTrack('sub', 2);
    expect(invoke).not.toHaveBeenCalledWith('mpv_set', expect.anything());
    expect(library.audioLang).toBe('fre');
    player.selectTrack('audio', 1);
    player.selectTrack('sub', 'no');
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'aid', value: '1' });
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'sid', value: 'no' });
  });

  it('reapplies the requested variant when a new period reuses track IDs in a different order', () => {
    player.play({ id: 'film', live: false, url: 'test:film', title: 'Film', subtitle: '' });
    report(video);
    player.selectQuality(1);
    invoke.mockClear();
    const reordered = [{ ...video[1], id: 1 }, { ...video[0], id: 2 }];
    report(reordered);
    expect(selected()).toEqual([2]);
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'vid', value: '2' });
    invoke.mockClear();
    report(reordered);
    expect(invoke).not.toHaveBeenCalledWith('mpv_set', { name: 'vid', value: '2' });
    report(reordered.map((tr) => ({ ...tr, group: 77 })));
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'vid', value: '2' });
  });

  it('only reapplies a preferred height when it is offered and pins a single adaptive track', () => {
    library.videoHeight = 720;
    player.play({ id: 'film', live: false, url: 'test:film', title: 'Film', subtitle: '' });
    report([video[1], { type: 'video', id: 3, image: true, selected: false }]);
    expect(player.qualityOptions).toEqual([]);
    report(video);
    expect(selected()).toEqual([1]);
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'vid', value: '1' });
  });
});

describe('Audio and subtitles of a title', () => {
  const play = (series: string, episode: string) =>
    player.play({ id: series + episode, live: false, url: 'test:' + episode, title: episode, subtitle: '', media: { kind: 'episode', item: { id: series }, episode: { id: episode } } as unknown as Media });
  const track = (type: 'audio' | 'sub', id: number, lang: string, selected = false, title?: string): Track => ({ type, id, lang, selected, title });
  const dubbed = [track('audio', 1, 'fre', true), track('audio', 2, 'eng'), track('sub', 1, 'fre', false, 'Forced'), track('sub', 2, 'fre', false, 'Full')];
  const sets = () => invoke.mock.calls.filter(([name, args]) => name === 'mpv_set' && ['aid', 'sid'].includes((args as { name: string }).name)).map(([, args]) => Object.values(args as object).join('='));
  const pick = () => {
    play('show', '1');
    report(dubbed);
    player.selectTrack('audio', 2);
    report([track('audio', 1, 'fre'), track('audio', 2, 'eng', true), ...dubbed.slice(2)]);
    player.selectTrack('sub', 2);
    invoke.mockClear();
  };
  afterEach(() => {
    for (const title of ['show', 'other']) library.setTrackPair(title, undefined);
    library.setSubtitles({ lang: null, off: false, captions: false });
  });

  it('come back in the next episode, whatever was picked elsewhere since', () => {
    pick();
    play('other', '1');
    report(dubbed);
    player.selectTrack('audio', 1);
    player.selectTrack('sub', 'no');
    play('show', '2');
    invoke.mockClear();
    const next = [track('audio', 1, 'en'), track('audio', 2, 'fr', true), track('sub', 1, 'fr', false, 'Full'), track('sub', 2, 'fr', false, 'Forced')];
    report(next);
    report(next);
    expect(sets()).toEqual(['aid=1', 'sid=1']);
    play('other', '2');
    invoke.mockClear();
    report(dubbed);
    expect(sets()).toEqual(['aid=1', 'sid=no']);
  });

  it('are left alone until the file has both', () => {
    pick();
    play('show', '2');
    invoke.mockClear();
    report(dubbed.slice(0, 2));
    expect(sets()).toEqual([]);
    report(dubbed);
    expect(sets()).toEqual(['aid=2', 'sid=2']);
  });

  it('do not undo a pick made before the file had both', () => {
    pick();
    play('show', '2');
    report(dubbed.slice(0, 2));
    player.selectTrack('audio', 1);
    invoke.mockClear();
    report(dubbed);
    expect(sets()).toEqual([]);
  });

  it('forget a pair once online subtitles or closed captions are shown', () => {
    const cc: Track = { type: 'sub', id: 3, codec: 'eia_608', selected: false };
    expect(pickedPair([...dubbed, { ...cc, id: -1, codec: 'subrip' }], 'sub', -1)).toBeUndefined();
    expect(pickedPair([...dubbed, cc], 'sub', 3)).toBeUndefined();
  });

  it('ask nothing of tracks a file does not name or have', () => {
    expect(pickedPair([{ type: 'audio', id: 1, lang: 'und', selected: true }], 'audio', 1)).toEqual({});
    expect(pairIds([], { sub: 'off' })).toBeNull();
    expect(pairIds([track('sub', 1, 'eng', true)], { sub: 'off' })).toEqual({ sid: 'no' });
    // The same language under another title, then a title alone.
    expect(pairIds(dubbed, { sub: { id: 9, lang: 'fr', title: 'SDH' } })).toEqual({ sid: 1 });
    expect(pairIds([track('audio', 4, 'und', false, 'VO')], { audio: { id: 1, title: 'VO' } })).toEqual({ aid: 4 });
    expect(pairIds([track('audio', 4, 'und', false, 'VF')], { audio: { id: 4, title: 'VO' } })).toBeNull();
  });
});

describe('Provider tracks', () => {
  it.each(['movie', 'episode'])('keeps alternate %s tracks through native playback and lets the viewer switch', async (kind) => {
    const tracks = [{ url: 'test:fr', language: 'fr', title: 'French' }];
    const film = { id: 'film', name: 'Film' };
    const show = { id: 'show', name: 'Show' };
    const episode = { id: 'ep', title: 'Episode', season: 1, number: 2 } as Episode;
    invoke.mockImplementation(async (name) => name === kind + '_url' ? { url: 'test:video', tracks } : name === 'episodes' ? [episode] : null);
    const source = { name: 'Source', provider: 'p', id: 'src', config: {} };
    store.sources = [source];
    store.catalogs = { src: { channels: [], movies: [film], series: [show] } as unknown as Catalog };
    if (kind === 'movie') {
      await store.playMovie({ source, id: 'movie', movie: film } as unknown as MovieItem);
    } else {
      await store.playEpisode({ source, id: 'series', series: show } as unknown as SeriesItem, episode);
    }
    expect(invoke).toHaveBeenCalledWith('mpv_play', expect.objectContaining({ tracks }));
    expect(await player.current!.free!()).toBe(true);
    expect(invoke).toHaveBeenCalledWith('connections', { source });
    report([
      { type: 'audio', id: 1, lang: 'en', selected: true },
      { type: 'audio', id: 2, lang: 'fr', selected: false },
      { type: 'sub', id: 1, lang: 'fr', selected: false },
    ]);
    player.selectTrack('audio', 2);
    player.selectTrack('sub', 1);
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'aid', value: '2' });
    expect(invoke).toHaveBeenCalledWith('mpv_set', { name: 'sid', value: '1' });
    expect(library.audioLang).toBe('fr');
    expect(library.subLang).toBe('fr');
  });
});
