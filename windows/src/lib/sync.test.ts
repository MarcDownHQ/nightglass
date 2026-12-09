import { describe, expect, it } from 'vitest';
import type { Channel, LiveItem, Source } from './models';
import { asStreamRef, findChannel, sameRef, streamRef, tidyCode } from './sync';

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
