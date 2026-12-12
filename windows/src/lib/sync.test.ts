import { describe, expect, it } from 'vitest';
import type { Channel, LiveItem, Source } from './models';
import { asShown, asStreamRef, asUploads, asViews, findChannel, heardView, isViaHost, missingViews, namesVia, opensAgainToShare, place, placedTiles, rateText, sameRef, streamRef, tidyCode, tileIndex, tilesToShare, viaHost } from './sync';

function item(provider: string, id: string, name: string, epgId: string | null = null): LiveItem {
  const source: Source = { id: `src-${provider}`, name: provider, provider, config: {} };
  const channel: Channel = { id, name, number: null, group: null, logo: null, epgId, stream: '', headers: {} };
  return { id: source.id + id, source, channel };
}

describe('findChannel', () => {
  const tf1 = item('xtream', '101', 'FR | TF1 HD', 'TF1.fr');
  const list = [item('m3u', '101', 'TF1', 'TF1.fr'), item('m3u', '8', 'TF1 FHD', 'tf1.fr@SD'), item('xtream', '102', 'TF1 HD')];

  it('finds the same channel of the same source type', () => {
    expect(findChannel(streamRef(tf1), [...list, item('xtream', '101', 'TF1 (renamed)')])?.channel.name).toBe('TF1 (renamed)');
  });

  it('finds nothing else: not the same id elsewhere, the same guide id or the same name', () => {
    expect(findChannel(streamRef(tf1), list)).toBeUndefined();
  });
});

describe('sameRef', () => {
  it('compares the source type and the channel, and nothing is the same as nothing else', () => {
    const ref = streamRef(item('m3u', '7', 'France 2'));
    expect(sameRef(ref, { ...ref, name: 'France 2 HD', epg: 'France2.fr' })).toBe(true);
    expect(sameRef(ref, { ...ref, channel: '8' })).toBe(false);
    expect(sameRef(ref, { ...ref, provider: 'xtream' })).toBe(false);
    expect(sameRef(null, null)).toBe(false);
  });
});

describe('asStreamRef', () => {
  it('keeps a well-formed stream and nothing else', () => {
    const ref = { provider: 'm3u', channel: '7', name: 'France 2', epg: null };
    expect(asStreamRef(ref)).toEqual(ref);
    expect(asStreamRef({ provider: 'm3u', channel: '7', name: 'France 2' })).toEqual(ref);
    expect(asStreamRef({ provider: 'm3u', channel: '7' })).toBeNull();
    expect(asStreamRef({ provider: 'm3u', channel: 7, name: 'x' })).toBeNull();
    expect(asStreamRef('TF1')).toBeNull();
    expect(asStreamRef(null)).toBeNull();
  });
});

describe('tidyCode', () => {
  it.each([
    ['1234567-guitar-revenge', '1234567-guitar-revenge'],
    [' 1234567 Guitar  Revenge ', '1234567-guitar-revenge'],
    ['1234567 - guitar - revenge', '1234567-guitar-revenge'],
  ])('%s', (typed, code) => {
    expect(tidyCode(typed)).toBe(code);
  });
});

describe('what the host shows', () => {
  const tf1 = { provider: 'm3u', channel: '7', name: 'TF1', epg: null };
  const fr2 = { provider: 'm3u', channel: '8', name: 'France 2', epg: null };

  it('is read from the session, a grid this app cannot lay out being a single picture', () => {
    const shown = asShown({ views: [{ id: 'tile2', stream: tf1 }, { id: 'tile0', stream: null }, { nope: 1 }], main: 'tile0', grid: { count: 2, arrangement: 'main' } });
    expect(shown).toEqual({ views: [{ id: 'tile2', stream: tf1 }, { id: 'tile0', stream: null }], main: 'tile0', grid: { count: 2, arrangement: 'main' } });
    expect(asShown({ views: [], main: null, grid: { count: 3, arrangement: 'main' } })?.grid).toBeNull();
    expect(asShown({ views: [], main: 'x', grid: { count: 4, arrangement: 'odd' } })?.grid).toEqual({ count: 4, arrangement: 'equal' });
    expect(asShown({ main: 'main' })).toBeNull();
    expect(asShown(null)).toBeNull();
  });

  it('is followed by a single player on the view with the sound, else the first', () => {
    expect(heardView({ views: [{ id: 'tile0', stream: tf1 }, { id: 'tile1', stream: fr2 }], main: 'tile1', grid: null })?.stream).toBe(fr2);
    expect(heardView({ views: [{ id: 'main', stream: tf1 }], main: null, grid: null })?.stream).toBe(tf1);
    expect(heardView({ views: [], main: 'main', grid: null })).toBeUndefined();
  });

  it('places each tile once, in the grid\'s order, no more than the grid holds', () => {
    const shown = {
      views: [
        { id: 'tile3', stream: fr2 },
        { id: 'main', stream: tf1 },
        { id: 'tile3', stream: tf1 },
        { id: 'tile1', stream: null },
        { id: 'tile0', stream: tf1 },
      ],
      main: 'tile3',
      grid: { count: 2 as const, arrangement: 'equal' as const },
    };
    expect(placedTiles(shown)).toEqual([
      { index: 3, stream: fr2 },
      { index: 1, stream: null },
    ]);
    expect(tileIndex('tile9')).toBeNull();
    expect(tileIndex(null)).toBeNull();
  });
});

describe('passed on by the host', () => {
  const ref = { provider: 'xtream', channel: '101', name: 'TF1', epg: 'TF1.fr' };

  it('plays the host\'s view at the relay\'s address, under a source of its own', () => {
    const passed = viaHost('tile2', ref, 'http://127.0.0.1:4000/abc/index.m3u8', 'via host');
    expect(passed.channel.stream).toBe('http://127.0.0.1:4000/abc/index.m3u8');
    expect(passed.playback).toEqual({ url: 'http://127.0.0.1:4000/abc/index.m3u8', headers: {} });
    expect(passed.channel.group).toBe('via host');
    expect(passed.id).not.toBe(viaHost('tile2', { ...ref, channel: '102' }, 'x', 'via host').id);
    expect(isViaHost(passed)).toBe(true);
    expect(isViaHost(item('xtream', '101', 'TF1'))).toBe(false);
    expect(isViaHost(null)).toBe(false);
  });

  it('reads the uploads and views as sent, dropping the rest', () => {
    expect(asUploads([{ follower: 1, views: ['main', 3], rate: 250_000 }, { follower: 'x' }, null])).toEqual([{ follower: 1, views: ['main'], rate: 250_000 }]);
    expect(asUploads(undefined)).toEqual([]);
    expect(asViews(['tile0', 1, null])).toEqual(['tile0']);
    expect(asViews('main')).toEqual([]);
  });

  it('says an upload in megabits per second', () => {
    expect(rateText(625_000)).toBe('5.0 Mb/s');
    expect(rateText(0)).toBe('0.0 Mb/s');
  });
});

describe('the host\'s views as placed here', () => {
  const tf1 = { provider: 'xtream', channel: '101', name: 'TF1', epg: null };
  const fr2 = { provider: 'xtream', channel: '102', name: 'France 2', epg: null };
  const m6 = { provider: 'xtream', channel: '103', name: 'M6', epg: null };
  const own = item('xtream', '101', 'TF1');
  const passed = viaHost('tile1', fr2, 'http://127.0.0.1:4000/abc/index.m3u8', 'via host');

  it('opens its own channel first, then the host\'s feed, else nothing', () => {
    expect(place('tile0', tf1, own, passed)).toEqual({ view: 'tile0', stream: tf1, item: own, via: 'own' });
    expect(place('tile1', fr2, undefined, passed)).toEqual({ view: 'tile1', stream: fr2, item: passed, via: 'host' });
    expect(place('tile2', m6, null, null)).toEqual({ view: 'tile2', stream: m6, item: null, via: 'none' });
  });

  it('reports the views it cannot open itself, and names the channels by how they play', () => {
    const placed = [place('tile0', tf1, own, null), place('tile1', fr2, null, passed), place('tile2', m6, null, null), place('tile3', null, null, null)];
    expect(missingViews(placed)).toEqual(['tile1', 'tile2']);
    expect(namesVia(placed, 'none', (s) => s.name)).toEqual(['M6']);
    expect(namesVia(placed, 'host', (s) => s.name)).toEqual(['France 2']);
    expect(missingViews([])).toEqual([]);
  });
});

describe('opened again to be passed on', () => {
  const own = item('m3u', '7', 'France 2');
  const locked = { ...item('m3u', '8', 'Canal+'), channel: { ...item('m3u', '8', 'Canal+').channel, protected: true } };
  const passed = viaHost('main', streamRef(own), 'http://127.0.0.1:1/x', 'via host');
  const upFront = { ...item('plugin', '9', 'Arte'), playback: { url: 'http://arte/live.m3u8', headers: {} } };

  it('is a live channel of this app opened while its view could not be passed on', () => {
    expect(opensAgainToShare(own, false, false)).toBe(true);
  });

  it('is not one already opened to be passed on, nor one not opened yet', () => {
    expect(opensAgainToShare(own, true, false)).toBe(false);
    expect(opensAgainToShare(own, null, false)).toBe(false);
    expect(opensAgainToShare(own, undefined, false)).toBe(false);
    expect(opensAgainToShare(null, false, false)).toBe(false);
  });

  it('is never one played through the host, one with its own playback, or a protected one', () => {
    expect(opensAgainToShare(passed, false, false)).toBe(false);
    expect(opensAgainToShare(upFront, false, false)).toBe(false);
    expect(opensAgainToShare(locked, false, false)).toBe(false);
    expect(opensAgainToShare(own, false, true)).toBe(false);
  });

  it('picks the tiles on screen that are, in the grid\'s order', () => {
    const tiles = [
      { item: own, shared: false, decoded: null },
      { item: item('m3u', '10', 'TF1'), shared: true, decoded: null },
      { item: passed, shared: false, decoded: null },
      { item: item('m3u', '11', 'M6'), shared: false, decoded: null },
    ];
    expect(tilesToShare(tiles, [3, 0, 1, 2])).toEqual([3, 0]);
    expect(tilesToShare(tiles, [1, 2])).toEqual([]);
    expect(tilesToShare([...tiles.slice(0, 3), { item: item('m3u', '12', 'W9'), shared: false, decoded: 720 }], [0, 3])).toEqual([0]);
    expect(tilesToShare([{ item: null, shared: null, decoded: null }, ...tiles.slice(1)], [0, 1, 2, 3])).toEqual([3]);
  });
});
