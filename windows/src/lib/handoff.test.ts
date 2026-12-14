import { describe as suite, it, expect, vi } from 'vitest';
import { describe, match, validOffer, Receiver, Sender } from './handoff';
import type { LiveItem } from './models';

const row = {
  source: { id: 'one', provider: 'm3u', config: { password: 'secret' } },
  channel: { id: 'https://test/secret', name: 'France 3' },
} as unknown as LiveItem;

suite('Handoff', () => {
  it('does not advertise a name taken from the playlist URL', async () => {
    const channel = { ...row.channel, id: 'https://test/private?key=x#2', name: 'private' };
    expect(await describe({ kind: 'live', item: { ...row, channel } })).toBeNull();
  });
  it('only matches an unambiguous local channel and never exchanges raw IDs or settings', async () => {
    const offer = (await describe({ kind: 'live', item: row }))!;
    expect(validOffer(offer)).toBe(true);
    expect(JSON.stringify(offer)).not.toContain('secret');
    const remote = { ...row, source: { ...row.source, id: 'two' } };
    expect(await match(offer, [remote], (r) => r.channel)).toBe(remote);
    expect(await match(offer, [remote, row], (r) => r.channel)).toBeNull();
    expect(await match(offer, [{ ...remote, channel: { ...row.channel, id: 'another' } }], (r) => r.channel)).toBeNull();
    expect(validOffer({ ...offer, position: -5 })).toBe(false);
    expect(validOffer({ ...offer, duration: 2700 })).toBe(true);
    expect(validOffer({ ...offer, duration: Infinity })).toBe(false);
    expect(validOffer({ ...offer, name: row.channel.id })).toBe(false);
  });
  it('scopes matching numeric channel IDs to the configured server', async () => {
    const xtream = (server: string) => ({
      ...row,
      source: { ...row.source, provider: 'xtream', config: { server } },
      channel: { ...row.channel, id: '3' },
    });
    const offer = (await describe({ kind: 'live', item: xtream('https://one.test/') }))!;
    const same = xtream('https://one.test');
    const other = xtream('https://two.test');
    expect(JSON.stringify(offer)).not.toContain('one.test');
    expect(await match(offer, [other], (r) => r.channel)).toBeNull();
    expect(await match(offer, [other, same], (r) => r.channel)).toBe(same);
  });
  it('claims once, waits for stop and rejects competing receivers', async () => {
    const s = new Sender();
    s.token = 'session';
    let finish!: () => void;
    const stop = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
    const ack = vi.fn();
    const moving = s.release('session', stop).then(ack);
    expect(await s.release('session', stop)).toBe(false);
    expect(ack).not.toHaveBeenCalled();
    finish();
    await moving;
    expect(ack).toHaveBeenCalledWith(true);
    expect(stop).toHaveBeenCalledTimes(1);
  });
  it('fails closed on stop failure and on a stale session', async () => {
    const s = new Sender();
    s.token = 'new';
    const stop = vi.fn(async () => {
      throw Error('still playing');
    });
    expect(await s.release('old', stop)).toBe(false);
    await expect(s.release('new', stop)).rejects.toThrow();
    expect(await s.release('new', stop)).toBe(false);
  });
  it('accepts a matching acknowledgement only once, never after disconnect', () => {
    const r = new Receiver();
    const ticket = { session: 'a', token: '1', request: 'b' };
    r.pending = ticket;
    for (const key of Object.keys(ticket)) expect(r.consume({ ...ticket, [key]: 'bad' })).toBe(false);
    r.pending = null;
    expect(r.consume(ticket)).toBe(false);
    r.pending = ticket;
    expect(r.consume(ticket)).toBe(true);
    expect(r.consume(ticket)).toBe(false);
  });
});
