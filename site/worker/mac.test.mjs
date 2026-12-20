import test from 'node:test';
import assert from 'node:assert/strict';
import { createHmac, randomUUID } from 'node:crypto';
import { handle } from './mac.mjs';

const env = {
  PADDLE_TOKEN: 'test_fixture', PADDLE_PRICE: 'pri_' + 'a'.repeat(26), MAC_SALES: 'sandbox',
  PADDLE_WEBHOOK_SECRET: randomUUID(), LICENSE_SECRET: randomUUID(), PADDLE_API_KEY: randomUUID(),
  RESEND_API_KEY: randomUUID(), TEST_RECIPIENT: 'sandbox@example.invalid',
};
const base = 'https://nightglass-sandbox.marcdown.dev/mac/';
const order = {
  id: 'txn_' + 'b'.repeat(26), status: 'completed', customer: { email: 'buyer@example.invalid' },
  items: [{ quantity: 1, price: { id: env.PADDLE_PRICE, billing_cycle: null } }],
};

function event(data, age = 0, secret = env.PADDLE_WEBHOOK_SECRET) {
  const ts = Math.floor(Date.now() / 1000) - age;
  const body = JSON.stringify({ event_type: 'transaction.completed', data });
  const digest = createHmac('sha256', secret).update(ts + ':' + body).digest('hex');
  return new Request(base + 'webhook', { method: 'POST', headers: { 'Paddle-Signature': 'ts=' + ts + ';h1=' + digest }, body });
}

const validate = (key) => new Request(base + 'validate', { method: 'POST', body: JSON.stringify({ key }) });
const unexpected = () => assert.fail('Unexpected outbound request');

test('checkout is disabled until configured and never exposes server secrets', async () => {
  const page = (config) => handle(new Request(base + 'checkout'), config, unexpected);
  assert.equal((await page({})).status, 503);
  assert.equal((await page({ ...env, MAC_SALES: 'live' })).status, 503);
  const html = await (await page(env)).text();
  assert.match(html, /Paddle.Environment.set\("sandbox"\)/);
  assert.ok(html.includes(env.PADDLE_PRICE));
  for (const secret of [env.PADDLE_API_KEY, env.RESEND_API_KEY, env.PADDLE_WEBHOOK_SECRET, env.LICENSE_SECRET]) assert.ok(!html.includes(secret));
});

test('rejects invalid signatures and ignores unrelated or incomplete payments', async () => {
  for (const request of [event(order, 90), event(order, 0, 'incorrect')]) assert.equal((await handle(request, env, unexpected)).status, 401);
  for (const changes of [{ status: 'paid' }, { items: [] }, { subscription_id: 'subscription' },
    { items: [{ ...order.items[0], quantity: 2 }] }, { items: [{ quantity: 1, price: { id: 'other', billing_cycle: null } }] }]) {
    assert.equal((await handle(event({ ...order, ...changes }), env, unexpected)).status, 200);
  }
});

test('verified checkout issues one stable key, refunds revoke it, outages stay distinguishable', async () => {
  const deliveries = [];
  const send = async (url, options) => {
    if (url.startsWith('https://sandbox-api.paddle.com/transactions/' + order.id + '?')) return Response.json({ data: order });
    assert.equal(url, 'https://api.resend.com/emails');
    const email = JSON.parse(options.body);
    assert.deepEqual(email.to, [env.TEST_RECIPIENT]);
    deliveries.push({ key: email.text.split('\n\n')[1], id: options.headers['Idempotency-Key'] });
    return new Response();
  };
  for (let i = 0; i < 2; i++) assert.equal((await handle(event(order), env, send)).status, 200);
  assert.deepEqual(deliveries[0], deliveries[1]);
  const { key } = deliveries[0];
  assert.equal((await handle(validate(key), env, send)).status, 200);
  assert.equal((await handle(validate(key + 'x'), env, unexpected)).status, 403);
  assert.equal((await handle(validate(key), { ...env, LICENSE_SECRET: randomUUID() }, unexpected)).status, 403);
  const unavailable = async () => new Response(null, { status: 500 });
  assert.equal((await handle(validate(key), env, unavailable)).status, 503);
  for (const action of ['refund', 'chargeback', 'credit']) {
    const revoked = async () => Response.json({ data: { ...order, adjustments: [{ action, status: 'approved' }] } });
    assert.equal((await handle(validate(key), env, revoked)).status, 403);
  }
});
