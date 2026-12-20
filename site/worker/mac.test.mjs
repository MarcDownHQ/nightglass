import test from 'node:test';
import assert from 'node:assert/strict';
import { createHmac, randomUUID } from 'node:crypto';
import worker, { handle } from './mac.mjs';

const deliveries = () => {
  const values = new Map();
  return { get: key => values.get(key), put: (key, value) => values.set(key, value) };
};
const env = {
  DELIVERIES: deliveries(),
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

test('validation rejects malformed and oversized inputs before querying Paddle', async () => {
  for (const body of ['null', '[1]', '{}', '{', '{"key":["a"]}']) {
    assert.equal((await worker.fetch(new Request(base + 'validate', { method: 'POST', body }), env)).status, 400);
  }
  assert.equal((await worker.fetch(validate('é'.repeat(130)), env)).status, 413);
});

function paddle(adjustments = []) {
  return async url => {
    if (url === 'https://sandbox-api.paddle.com/transactions/' + order.id) return Response.json({ data: order });
    assert.equal(url, 'https://sandbox-api.paddle.com/adjustments?transaction_id=' + order.id + '&status=approved&action=refund,credit,chargeback&per_page=1');
    return Response.json({ data: adjustments });
  };
}

test('retries failed email and skips previously fulfilled orders, including older prices', async () => {
  const live = { ...env, MAC_SALES: 'live', DELIVERIES: deliveries(), PADDLE_TOKEN: 'live_fixture' };
  const host = 'https://nightglass.marcdown.dev/mac/webhook';
  const issue = () => new Request(host, event(order));
  let email, calls = 0;
  let buyer;
  const send = async (url, options) => {
    if (url === 'https://api.paddle.com/transactions/' + order.id + '?include=customer') {
      return Response.json({ data: { ...order, customer: buyer } });
    }
    if (url.startsWith('https://api.paddle.com/adjustments?')) return Response.json({data: []});
    assert.equal(url, 'https://api.resend.com/emails');
    email = JSON.parse(options.body);
    assert.deepEqual(email.to, [buyer.email]);
    assert.equal(options.headers['Idempotency-Key'], 'nightglass/' + order.id);
    return new Response(null, {status: ++calls === 1 ? 500 : 200});
  };
  assert.equal((await handle(issue(), live, send)).status, 503);
  buyer = order.customer;
  assert.equal((await handle(issue(), live, send)).status, 503);
  assert.equal((await handle(issue(), live, send)).status, 200);
  assert.equal((await handle(issue(), live, unexpected)).status, 200);
  assert.equal(calls, 2);
  assert.equal((await handle(validate(email.text.split('\n\n')[1]), env, unexpected)).status, 403);
});

test('historical lifetime orders survive pricing changes and outages, but refunds revoke keys', async () => {
  let key;
  const send = async (url, options) => {
    if (url === 'https://sandbox-api.paddle.com/transactions/' + order.id + '?include=customer') return Response.json({ data: order });
    if (url.includes('/adjustments?')) return paddle()(url);
    assert.equal(url, 'https://api.resend.com/emails');
    const email = JSON.parse(options.body);
    assert.deepEqual(email.to, [env.TEST_RECIPIENT]);
    key = email.text.split('\n\n')[1];
    return new Response();
  };
  const changed = { ...env, PADDLE_PREVIOUS_PRICES: 'pri_' + 'd'.repeat(26) + ', ' + env.PADDLE_PRICE, PADDLE_PRICE: 'pri_' + 'c'.repeat(26) };
  assert.equal((await handle(event(order), changed, send)).status, 200);
  const verify = { ...changed, PADDLE_TOKEN: null, PADDLE_WEBHOOK_SECRET: null, RESEND_API_KEY: null, DELIVERIES: null };
  assert.equal((await handle(validate(key), verify, paddle())).status, 200);
  assert.equal((await handle(validate(key + 'x'), verify, unexpected)).status, 403);
  assert.equal((await handle(validate(key), verify, paddle(null))).status, 503);
  const unavailable = async () => new Response(null, { status: 500 });
  assert.equal((await handle(validate(key), verify, unavailable)).status, 503);
  for (const action of ['refund', 'chargeback', 'credit']) {
    const revoked = paddle([{ action, status: 'approved', transaction_id: order.id }]);
    assert.equal((await handle(validate(key), verify, revoked)).status, 403);
  }
});

test('delayed webhook retries unavailable adjustment checks and skips refunded orders', async () => {
  const config = { ...env, DELIVERIES: deliveries() };
  let checks = 0;
  const send = async url => {
    if (url === 'https://sandbox-api.paddle.com/transactions/' + order.id + '?include=customer') return Response.json({ data: order });
    assert.ok(url.startsWith('https://sandbox-api.paddle.com/adjustments?'));
    if (++checks === 1) return new Response(null, { status: 500 });
    return paddle([{ action: 'refund', status: 'approved', transaction_id: order.id }])(url);
  };
  assert.equal((await handle(event(order), config, send)).status, 503);
  assert.equal((await handle(event(order), config, send)).status, 200);
  assert.equal(checks, 2);
  assert.equal(config.DELIVERIES.get(order.id), undefined);
});
