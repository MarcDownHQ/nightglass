import { describe, expect, it } from 'vitest';
import type { Channel, LiveItem, Source } from './models';
import { findChannel, sameRef, streamRef, tidyCode } from './sync';

function item(provider: string, id: string, name: string, epgId: string | null = null): LiveItem {
  const source: Source = { id: `src-${provider}`, name: provider, provider, config: {} };
  const channel: Channel = { id, name, number: null, group: null, logo: null, epgId, stream: '', headers: {} };
  return { id: source.id + id, source, channel };
}

describe('findChannel', () => {
  const tf1 = item('xtream', '101', 'FR | TF1 HD', 'TF1.fr');
  const list = [item('m3u', '7', 'France 2', 'France2.fr'), item('m3u', '8', 'TF1 FHD', 'tf1.fr@SD'), item('m3u', '9', 'TF1')];

  it('finds the same channel of the same source type first', () => {
    expect(findChannel(streamRef(tf1), [...list, tf1])).toBe(tf1);
  });

  it('then the same guide id, then the same name', () => {
    expect(findChannel(streamRef(tf1), list)?.channel.id).toBe('8');
    const noGuide = { ...streamRef(tf1), epg: null };
    expect(findChannel(noGuide, list)?.channel.id).toBe('8');
    expect(findChannel({ ...noGuide, name: 'TF1' }, [list[2]])?.channel.id).toBe('9');
  });

  it('finds nothing for a channel the sources lack', () => {
    expect(findChannel({ provider: 'ppv', channel: 'ucl-1', name: 'Real Madrid vs PSG', epg: null }, list)).toBeUndefined();
  });
});

describe('sameRef', () => {
  it('compares every field, and nothing is the same as nothing else', () => {
    const ref = streamRef(item('m3u', '7', 'France 2'));
    expect(sameRef(ref, { ...ref })).toBe(true);
    expect(sameRef(ref, { ...ref, channel: '8' })).toBe(false);
    expect(sameRef(null, null)).toBe(false);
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
