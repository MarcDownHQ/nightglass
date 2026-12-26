import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { request } from 'node:http';
import { DatabaseSync } from 'node:sqlite';
import { issue, sales, snapshot } from './data.mjs';
import { start } from './server.mjs';
import { readKey } from '../worker/signing.mjs';

function database() {
  const db = new DatabaseSync(':memory:');
  for (const file of ['0001_licenses.sql', '0002_trial_unlock.sql']) {
    db.exec(readFileSync(new URL('../worker/migrations/' + file, import.meta.url), 'utf8'));
  }
  return db;
}

test('gift creation refuses duplicates, never stores a raw key and retrieves only active gifts', async () => {
  const db = database();
  const secret = crypto.randomUUID();
  const gift = (label, retrieve = false) => issue(label, retrieve, secret, sql => db.prepare(sql).all());
  assert.equal(await gift("quote'"), null);
  assert.equal(await gift('a'.repeat(49)), null);
  assert.equal(await gift('test-1', true), null);
  const key = await gift('test-1');
  assert.ok(key && readKey(key) === key);
  assert.equal(await gift('test-1'), null);
  assert.equal(await gift('test-1', true), key);
  assert.notEqual(await gift('test-2'), key);
  assert.ok(!JSON.stringify(db.prepare('SELECT * FROM licenses').all()).includes(key));
  db.exec('UPDATE licenses SET revoked=1');
  assert.equal(await gift('test-1', true), null);
  assert.equal(await gift('test-1'), null);
});

test('trial cohorts partition devices and store receipts stay private even if Paddle fails', async () => {
  const db = database();
  db.exec(`INSERT INTO trials VALUES ('a',unixepoch(),0), ('b',unixepoch()-604800,0),
    ('c',unixepoch(),1), ('d',unixepoch()-700000,NULL);
    INSERT INTO licenses (digest,provider,reference,created) VALUES ('abcdef','google','receipt',1)`);
  const result = await snapshot(sql => db.prepare(sql).all(), async () => { throw Error('offline'); });
  assert.equal(result.orders, null);
  assert.equal(result.licenses[0].id, 'abcdef');
  assert.ok(!JSON.stringify(result).includes('receipt'));
  for (const field of ['started','running','unlocked','expired','unknown']) {
    assert.equal(result.trials.reduce((n, t) => n + t[field], 0), field === 'started' ? 4 : 1);
  }
});

test('D1 list continues beyond the first thousand rows', async () => {
  const db = database();
  const insert = db.prepare("INSERT INTO licenses (digest,provider,reference,created) VALUES (?,'gift',?,0)");
  for (let i = 0; i < 1001; i++) insert.run(String(i), String(i));
  const result = await snapshot(sql => db.prepare(sql).all(), async () => []);
  assert.equal(result.licenses.length, 1001);
  assert.equal(result.licenses[0].id, '1000');
  assert.equal(result.licenses.at(-1).id, '0');
});

const page = (data, next) => Response.json({ data, meta: { pagination: { has_more: !!next, next } } });
const order = (id, currency, price = 'item') => ({
  id, status: 'completed', currency_code: currency, items: [{ quantity: 1, price: { id: price, billing_cycle: null } }],
  details: { totals: { total: '499' }, adjusted_totals: { earnings: '240' } },
});

test('Paddle pagination keeps each currency, adjusted earnings and approved refunds separate', async () => {
  const send = async url => {
    if (url.pathname === '/adjustments') return page([
      { action: 'refund', status: 'approved', transaction_id: 'a', totals: { total: '80' } },
      { action: 'credit', status: 'pending_approval', transaction_id: 'a', totals: { total: '31' } },
      { action: 'chargeback', status: 'approved', transaction_id: 'b', totals: { total: '499' } },
    ]);
    if (url.searchParams.has('after')) return page([order('b','USD')]);
    return page([order('a','EUR'), order('other','USD','unrelated')], 'https://api.paddle.com/transactions?after=a');
  };
  const rows = await sales('test', ['item'], send);
  assert.deepEqual(rows.map(o => [o.currency, o.gross, o.earned, o.refunded, o.credits, o.chargebacks]),
    [['EUR',499,240,80,0,0], ['USD',499,240,0,0,499]]);
  await assert.rejects(sales('test', ['item'], async () => page([], 'https://example.invalid/')), /pagination/);
});

test('loopback requires the launch token, matching origin and host, and never serves private files', async t => {
  const writes = [];
  const { server, url } = await start(async () => ({ ok: true }), async (name, retrieve) => {
    writes.push([name, retrieve]);
    return 'sample';
  });
  t.after(() => server.close());
  const { origin, hash } = new URL(url);
  const headers = { origin, authorization: 'Bearer ' + hash.slice(1) };
  const post = (path, h = headers, body = 'friend') => fetch(origin + path, { method: 'POST', headers: h, body });
  assert.equal(server.address().address, '127.0.0.1');
  assert.equal((await fetch(origin + '/data.mjs')).status, 403);
  assert.equal((await post('/gift', { origin })).status, 403);
  assert.equal((await post('/gift', { ...headers, origin: 'https://example.invalid' })).status, 403);
  assert.equal((await post('/gift', headers, 'x'.repeat(49))).status, 400);
  const status = await new Promise((resolve, reject) => {
    request(origin + '/gift', { method: 'POST', headers: { ...headers, host: 'example.invalid' } },
      res => { res.resume(); resolve(res.statusCode); }).on('error', reject).end('test');
  });
  assert.equal(status, 403);
  assert.equal(writes.length, 0);
  assert.deepEqual(await (await post('/snapshot')).json(), { ok: true });
  assert.equal((await post('/gift')).headers.get('cache-control'), 'no-store');
  assert.equal((await post('/retrieve')).status, 200);
  assert.deepEqual(writes, [['friend', false], ['friend', true]]);
});
