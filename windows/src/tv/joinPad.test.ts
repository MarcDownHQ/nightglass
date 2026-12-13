import { describe, expect, it } from 'vitest';
import { matches } from './joinPad';

describe('TV join keypad', () => {
  const words = ['ham', 'guide', 'guitarist', 'ideal', 'revenge'];

  it('narrows the list one key per letter, including ambiguous prefixes', () => {
    expect(matches(words, '4')).toEqual(['ham', 'guide', 'guitarist', 'ideal']);
    expect(matches(words, '484')).toEqual(['guide', 'guitarist']);
    expect(matches(words, '4848')).toEqual(['guitarist']);
    expect(matches(words, '738')).toEqual(['revenge']);
  });

  it('accepts letters from a keyboard and rejects impossible prefixes', () => {
    expect(matches(words, 'gu4t')).toEqual(['guitarist']);
    expect(matches(words, '1')).toEqual([]);
    expect(matches(words, 'ham2')).toEqual([]);
    expect(matches(words, '')).toEqual(words);
  });
});
