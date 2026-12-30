import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Track } from './tracks';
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
