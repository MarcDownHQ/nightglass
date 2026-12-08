import { describe, expect, it } from 'vitest';
import { findEpisode, findMovie, findPeerChannel, findSeries, findTiles, isSnapshot, positionNow, snapshot } from './handoff';
import type { Channel, Episode, LiveItem, Movie, MovieItem, Series, SeriesItem, Source } from './models';

const source = (provider: string): Source => ({ id: `src-${provider}`, name: provider, provider, config: {} });

function live(provider: string, id: string, name: string): LiveItem {
  const channel: Channel = { id, name, number: null, group: null, logo: null, epgId: null, stream: '', headers: {} };
  return { id: source(provider).id + id, source: source(provider), channel };
}

function film(provider: string, id: string, name: string): MovieItem {
  const movie: Movie = { id, name, group: null, poster: null, stream: '', rating: null, plot: null };
  return { id: source(provider).id + id, source: source(provider), movie };
}

function show(provider: string, id: string, name: string): SeriesItem {
  const series: Series = { id, name, group: null, poster: null, rating: null, plot: null };
  return { id: source(provider).id + id, source: source(provider), series };
}

const episode = (id: string, title: string, season: number | null, number: number | null): Episode => ({ id, title, season, number, stream: '', plot: null });

describe('snapshot', () => {
  it('names a live channel without its stream', () => {
    const s = snapshot({ title: 'TF1', live: live('m3u', '8', 'TF1'), time: 12, paused: false }, null, 1000);
    expect(s).toEqual({ v: 1, title: 'TF1', at: 1000, main: { kind: 'live', channel: { provider: 'm3u', channel: '8', name: 'TF1', epg: null } } });
    expect(JSON.stringify(s)).not.toContain('stream');
  });

  it('keeps where a film or an episode is', () => {
    const m = snapshot({ title: 'Sintel', vod: { kind: 'movie', item: film('xtream', '7', 'Sintel') }, time: 600, paused: true }, null, 1000);
    expect(m?.main).toEqual({ kind: 'movie', provider: 'xtream', id: '7', name: 'Sintel', time: 600, paused: true });
    const e = snapshot({ title: 'Pilot', vod: { kind: 'episode', item: show('xtream', '9', 'Lost'), episode: episode('91', 'Pilot', 1, 1) }, time: 30, paused: false }, null, 1000);
    expect(e?.main).toEqual({
      kind: 'episode',
      provider: 'xtream',
      series: { id: '9', name: 'Lost' },
      episode: { id: '91', title: 'Pilot', season: 1, number: 1 },
      time: 30,
      paused: false,
    });
  });

  it('gives the tiles of a multi-view, titled by the one heard', () => {
    const tiles = { layout: 2 as const, arrangement: 'equal', active: 1, items: [live('m3u', '1', 'TF1'), live('m3u', '2', 'France 2'), live('m3u', '3', 'M6'), null] };
    const s = snapshot(null, tiles, 1000);
    expect(s?.title).toBe('France 2');
    expect(s?.main).toBeUndefined();
    expect(s?.multiview?.tiles.map((t) => t?.name)).toEqual(['TF1', 'France 2']);
  });

  it('is null for nothing, an empty multi-view, or a stream it cannot name', () => {
    expect(snapshot(null, null, 0)).toBeNull();
    expect(snapshot(null, { layout: 4, arrangement: 'equal', active: 0, items: [null, null, null, null] }, 0)).toBeNull();
    expect(snapshot({ title: 'Replay', time: 0, paused: false }, null, 0)).toBeNull();
  });
});

describe('positionNow', () => {
  it('runs on with the time since, unless paused', () => {
    expect(positionNow({ time: 600, paused: false }, 1000, 6000)).toBe(605);
    expect(positionNow({ time: 600, paused: true }, 1000, 6000)).toBe(600);
  });

  it('ignores a clock behind and caps a clock far ahead', () => {
    expect(positionNow({ time: 600, paused: false }, 6000, 1000)).toBe(600);
    expect(positionNow({ time: 600, paused: false }, 0, 86_400_000)).toBe(1200);
  });
});

describe('finding what the other device plays', () => {
  it('finds a film by its id in the same source type, then by name', () => {
    const list = [film('m3u', '7', 'Sintel'), film('xtream', '70', 'Sintel')];
    expect(findMovie({ provider: 'xtream', id: '70', name: 'Sintel' }, list)).toBe(list[1]);
    expect(findMovie({ provider: 'stalker', id: '1', name: 'SINTEL' }, list)).toBe(list[0]);
    expect(findMovie({ provider: 'stalker', id: '1', name: 'Big Buck Bunny' }, list)).toBeUndefined();
  });

  it('finds a series, then its episode by id, by season and number, then by title', () => {
    const shows = [show('xtream', '9', 'Lost')];
    expect(findSeries({ provider: 'xtream', id: '9', name: 'Lost' }, shows)).toBe(shows[0]);
    expect(findSeries({ provider: 'm3u', id: 'x', name: 'lost' }, shows)).toBe(shows[0]);
    const eps = [episode('91', 'Pilot', 1, 1), episode('92', 'Tabula Rasa', 1, 3), episode('99', 'Journal de 20h', null, null)];
    expect(findEpisode({ id: '92', title: '', season: 1, number: 3 }, eps)).toBe(eps[1]);
    expect(findEpisode({ id: 'other', title: '', season: 1, number: 1 }, eps)).toBe(eps[0]);
    expect(findEpisode({ id: 'other', title: 'journal de 20h', season: null, number: null }, eps)).toBe(eps[2]);
  });

  it('leaves a tile empty when its channel is not in these sources', () => {
    const items = [live('m3u', '1', 'TF1')];
    const refs = [{ provider: 'm3u', channel: '1', name: 'TF1', epg: null }, null, { provider: 'ppv', channel: 'x', name: 'UCL', epg: null }];
    expect(findTiles(refs, items)).toEqual([items[0], null, null]);
  });

  it('reads only well-formed snapshots of this version', () => {
    expect(isSnapshot({ v: 1, title: 'TF1', at: 0 })).toBe(true);
    expect(isSnapshot({ v: 2, title: 'TF1', at: 0 })).toBe(false);
    expect(isSnapshot(null)).toBe(false);
    const movie = { kind: 'movie', provider: 'xtream', id: '7', name: 'Sintel', time: 600, paused: false };
    expect(isSnapshot({ v: 1, title: 'Sintel', at: 0, main: movie })).toBe(true);
    expect(isSnapshot({ v: 1, title: 'Sintel', at: 0, main: { ...movie, time: 'soon' } })).toBe(false);
    expect(isSnapshot({ v: 1, title: 'Sintel', at: 0, main: { ...movie, kind: 'replay' } })).toBe(false);
    expect(isSnapshot({ v: 1, title: 'TF1', at: 0, multiview: { layout: 3, arrangement: 'equal', active: 0, tiles: [] } })).toBe(false);
  });

  it('skips a malformed channel from a peer', () => {
    const items = [live('m3u', '1', 'TF1')];
    expect(findPeerChannel({ provider: 'm3u', channel: '1', name: 'TF1' }, items)).toBe(items[0]);
    expect(findPeerChannel({ provider: 'm3u', channel: 1 }, items)).toBeUndefined();
    expect(findTiles('not a list', items)).toEqual([]);
  });
});
