import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHmac, generateKeyPairSync, randomBytes, randomUUID, sign, X509Certificate } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import worker, { handle } from './license.mjs';
import { encode, licenseKey, readCode, readKey, readToken, sha256 } from './signing.mjs';

const schema = ['0001_licenses.sql', '0002_trial_unlock.sql']
  .map(file => readFileSync(new URL('./migrations/' + file, import.meta.url), 'utf8')).join('\n');
function database() {
  const db = new DatabaseSync(':memory:');
  db.exec(schema);
  const prepare = (sql, values = []) => ({
    bind: (...next) => prepare(sql, next),
    first: async () => db.prepare(sql).get(...values) ?? null,
    run: async () => ({ meta: { changes: Number(db.prepare(sql).run(...values).changes) } }),
  });
  return { prepare, batch: async list => { for (const one of list) await one.run(); }, raw: db };
}

const pair = generateKeyPairSync('ed25519');
const rsa = generateKeyPairSync('rsa', { modulusLength: 2048 });
const base = 'https://nightglass-sandbox.marcdown.dev';
const environment = (changes = {}) => ({
  DB: database(), SALES: 'sandbox', PADDLE_TOKEN: 'test_fixture', PADDLE_PRICE: 'pri_' + 'a'.repeat(26),
  PADDLE_WEBHOOK_SECRET: randomUUID(), LICENSE_SECRET: randomUUID(), PADDLE_API_KEY: randomUUID(),
  RESEND_API_KEY: randomUUID(), TEST_RECIPIENT: 'sandbox@example.invalid',
  TOKEN_KEY: encode(pair.privateKey.export({ type: 'pkcs8', format: 'der' })),
  TOKEN_PUBLIC: pair.publicKey.export({ format: 'jwk' }).x,
  GOOGLE_SERVICE_ACCOUNT: JSON.stringify({ client_email: 'checker@example.invalid', private_key: rsa.privateKey.export({ type: 'pkcs8', format: 'pem' }) }),
  ...changes,
});
const device = randomBytes(32).toString('hex');
const other = randomBytes(32).toString('hex');
const unexpected = url => assert.fail('Unexpected outbound request ' + url);
const now = () => Math.floor(Date.now() / 1000);

async function call(env, path, input, send = unexpected) {
  const pending = [];
  const response = await handle(new Request(base + path, { method: 'POST', body: JSON.stringify(input) }), env, send, work => pending.push(work));
  await Promise.all(pending);
  return { status: response.status, ...(await response.json()) };
}
const read = (env, token) => readToken(env.TOKEN_PUBLIC, token);

const orderFor = env => ({
  id: 'txn_' + 'b'.repeat(26), status: 'completed', customer: { email: 'buyer@example.invalid' },
  details: { totals: { total: '499' } },
  items: [{ quantity: 1, price: { id: env.PADDLE_PRICE, billing_cycle: null } }],
});
function provider(env, { adjustments = [], down = false, google = { purchaseState: 0, refundableQuantity: 1 }, mails = [] } = {}) {
  const order = orderFor(env);
  return async (url, init) => {
    if (down) return new Response('', { status: 500 });
    const { hostname, pathname } = new URL(url);
    if (hostname === 'sandbox-api.paddle.com') {
      assert.equal(init.headers.Authorization, 'Bearer ' + env.PADDLE_API_KEY);
      if (pathname === '/customers') return Response.json({ data: url.endsWith('buyer%40example.invalid') ? [{ id: 'ctm_' + 'c'.repeat(26) }] : [] });
      if (pathname === '/transactions') return Response.json({ data: [order] });
      if (pathname === '/transactions/' + order.id) return Response.json({ data: order });
      if (pathname === '/adjustments') return Response.json({ data: adjustments });
    }
    if (url === 'https://oauth2.googleapis.com/token') return Response.json({ access_token: 'granted' });
    if (hostname === 'androidpublisher.googleapis.com') {
      assert.equal(init.headers.Authorization, 'Bearer granted');
      return google ? Response.json(google) : new Response('', { status: 404 });
    }
    if (url === 'https://api.resend.com/emails') {
      mails.push({ ...JSON.parse(init.body), idempotency: init.headers['Idempotency-Key'] });
      return Response.json({ id: 'mail' });
    }
    return unexpected(url);
  };
}
function event(env, data, age = 0, secret = env.PADDLE_WEBHOOK_SECRET) {
  const ts = now() - age;
  const body = JSON.stringify({ event_type: 'transaction.completed', data });
  const digest = createHmac('sha256', secret).update(ts + ':' + body).digest('hex');
  return new Request(base + '/api/paddle', { method: 'POST', headers: { 'Paddle-Signature': 'ts=' + ts + ';h1=' + digest }, body });
}
async function buy(env, options = {}) {
  const mails = [];
  const response = await handle(event(env, orderFor(env)), env, provider(env, { ...options, mails }));
  return { status: response.status, mails, key: mails[0]?.text.match(/NG-[0-9A-Z-]{19}/)?.[0] };
}
const later = (env, seconds) => env.DB.raw.exec('UPDATE licenses SET checked = checked - ' + seconds);

test('nothing answers until it is configured for its own host', async () => {
  for (const env of [{}, environment({ SALES: undefined }), environment({ SALES: 'live' }), environment({ TOKEN_KEY: undefined }), environment({ LICENSE_SECRET: 'short' })]) {
    assert.equal((await call(env, '/api/trial', { device })).status, 503);
    assert.equal((await handle(new Request(base + '/buy'), env, unexpected)).status, 503);
  }
  assert.equal((await call(environment({ TEST_RECIPIENT: undefined }), '/api/recover', { email: 'a@b.co' })).status, 503);
});

test('closed sales leave trials and issued keys working', async () => {
  const host = 'https://nightglass.marcdown.dev';
  const env = environment({ SALES: undefined });
  const post = (path, input) => handle(new Request(host + path, { method: 'POST', body: JSON.stringify(input) }), env, unexpected);
  const key = await licenseKey(env.LICENSE_SECRET, 'paddle', 'txn_issued');
  env.DB.raw.prepare('INSERT INTO licenses (digest, provider, reference, created, checked) VALUES (?, ?, ?, ?, ?)').run(await sha256(key), 'paddle', 'txn_issued', now(), now());
  assert.equal((await post('/api/trial', { device })).status, 200);
  assert.equal((await post('/api/pair', { device })).status, 200);
  const activated = await post('/api/activate', { device, key });
  assert.equal(activated.status, 200);
  assert.equal((await post('/api/refresh', { device, token: (await activated.json()).token })).status, 200);
  const page = await handle(new Request(host + '/buy'), env, unexpected);
  assert.equal(page.status, 503);
  assert.match(await page.text(), /Sales are not open yet/);
});

test('checkout never exposes server secrets and speaks both languages', async () => {
  const env = environment();
  const page = async (lang, config = env) => (await handle(new Request(base + '/buy?lang=' + lang), config, unexpected)).text();
  const html = await page('en');
  assert.match(html, /Paddle.Environment.set\("sandbox"\)/);
  assert.match(html, /€4\.99, tax included/);
  assert.match(await page('fr'), /4,99 €, taxes comprises/);
  for (const path of ['terms', 'refunds', 'privacy']) {
    assert.match(html, new RegExp(`href="/${path}/"`));
    assert.match(await page('fr'), new RegExp(`href="/fr/${path}/"`));
  }
  for (const name of ['PADDLE_API_KEY', 'RESEND_API_KEY', 'PADDLE_WEBHOOK_SECRET', 'LICENSE_SECRET', 'TOKEN_KEY']) assert.ok(!html.includes(env[name]));
  assert.doesNotMatch(await page('en', environment({ PADDLE_TOKEN: 'live_x' })), /paddle\.js/);
});

test('malformed and oversized requests stop before any provider', async () => {
  const env = environment();
  const post = body => handle(new Request(base + '/api/activate', { method: 'POST', body }), env, unexpected);
  for (const body of ['null', '[1]', '{}', '{', JSON.stringify({ device: 'x', key: 'y' })]) assert.equal((await post(body)).status, 400);
  assert.equal((await post('é'.repeat(3000))).status, 413);
  assert.equal((await handle(new Request(base + '/api/activate'), env, unexpected)).status, 405);
  assert.equal((await call(env, '/api/none', {})).status, 404);
  assert.equal((await call(environment({ LIMIT: { limit: async () => ({ success: false }) } }), '/api/trial', { device })).status, 429);
});

test('a device keeps its first trial start whatever it sends later', async () => {
  const env = environment();
  const first = await read(env, (await call(env, '/api/trial', { device })).token);
  assert.equal(first.kind, 'trial');
  assert.equal(first.device, device);
  env.DB.raw.exec('UPDATE trials SET started = started - 604800');
  const again = await read(env, (await call(env, '/api/trial', { device })).token);
  assert.equal(again.started, first.started - 604800);
  const future = await read(env, (await call(env, '/api/trial', { device, started: now() + 9999 })).token);
  assert.equal(future.started, again.started);
  const older = await read(env, (await call(env, '/api/trial', { device, started: 1000 })).token);
  assert.equal(older.started, 1000);
  const { token } = await call(env, '/api/trial', { device: other });
  assert.ok((await read(env, token)).started >= first.started);
  assert.equal((await read(env, (await call(env, '/api/refresh', { device: other, token })).token)).kind, 'trial');
});

test('an edited, foreign or misplaced token is refused', async () => {
  const env = environment();
  const { token } = await call(env, '/api/trial', { device });
  const [body, signature] = token.split('.');
  const longer = encode(JSON.stringify({ ...await read(env, token), started: now() + 99999 }));
  for (const bad of [longer + '.' + signature, body, body + '.' + signature + '.x', '', null, body + '.!!']) {
    assert.equal((await call(env, '/api/refresh', { device, token: bad })).status, 403);
  }
  assert.equal((await call(env, '/api/refresh', { device: other, token })).status, 403);
});

test('a payment sends one key that unlocks any number of devices', async () => {
  const env = environment();
  const { status, mails, key } = await buy(env);
  assert.equal(status, 200);
  assert.deepEqual(mails[0].to, ['sandbox@example.invalid']);
  assert.equal(mails[0].from, 'Nightglass <support@marcdown.dev>');
  assert.equal((await buy(environment({ MAIL_FROM: 'test@example.invalid' }))).mails[0].from, 'Nightglass <test@example.invalid>');
  assert.match(mails[0].text, /nightglass-sandbox\.marcdown\.dev\/activate\//);
  assert.equal((await buy(env)).mails.length, 0);
  for (const id of [device, other]) {
    const { token } = await call(env, '/api/activate', { device: id, key: key.toLowerCase().replaceAll('-', ' ') }, provider(env));
    assert.deepEqual({ ...await read(env, token), at: 0, license: 0 }, { v: 1, kind: 'owned', device: id, license: 0, at: 0 });
  }
  assert.ok(!JSON.stringify(env.DB.raw.prepare('SELECT * FROM licenses').all()).includes(key));
  assert.equal((await call(env, '/api/activate', { device, key: 'NG-0000-0000-0000-0000' })).status, 403);
  assert.equal((await call(env, '/api/activate', { device, key: 7 })).status, 403);
});

test('bad signatures and unrelated payments issue nothing', async () => {
  const env = environment();
  const order = orderFor(env);
  for (const request of [event(env, order, 90), event(env, order, 0, 'incorrect')]) assert.equal((await handle(request, env, unexpected)).status, 401);
  for (const changes of [{ status: 'paid' }, { items: [] }, { subscription_id: 'subscription' }, { items: [{ ...order.items[0], quantity: 2 }] }]) {
    assert.equal((await handle(event(env, { ...order, ...changes }), env, unexpected)).status, 200);
  }
  assert.equal(env.DB.raw.prepare('SELECT COUNT(*) AS n FROM licenses').get().n, 0);
});

test('a failed email is sent again on the next attempt', async () => {
  const env = environment();
  const working = provider(env);
  const failing = async (url, init) => url.includes('resend') ? new Response('', { status: 500 }) : working(url, init);
  await assert.rejects(handle(event(env, orderFor(env)), env, failing));
  assert.equal((await buy(env)).mails.length, 1);
});

test('a refund takes the licence away and an outage does not', async () => {
  const env = environment();
  const { key } = await buy(env);
  const { token } = await call(env, '/api/activate', { device, key }, provider(env));
  later(env, 4000);
  assert.equal((await call(env, '/api/refresh', { device, token }, provider(env, { down: true }))).status, 200);
  const adjustments = [{ transaction_id: orderFor(env).id, status: 'approved', action: 'refund', type: 'full' }];
  const refused = await call(env, '/api/refresh', { device, token }, provider(env, { adjustments }));
  assert.deepEqual(refused, { status: 403, error: 'revoked' });
  assert.equal((await call(env, '/api/activate', { device: other, key })).status, 403);
  assert.equal((await buy(environment(), { adjustments })).mails.length, 0);
});

test('a refund brings back the trial this device already had, not a new one', async () => {
  const env = environment();
  await call(env, '/api/trial', { device });
  const { started } = await env.DB.prepare('SELECT started FROM trials WHERE device = ?').bind(device).first();
  const { key } = await buy(env);
  const { token } = await call(env, '/api/activate', { device, key }, provider(env));
  later(env, 4000);
  const adjustments = [{ transaction_id: orderFor(env).id, status: 'approved', action: 'refund', type: 'full' }];
  const refunded = await call(env, '/api/refresh', { device, token }, provider(env, { adjustments }));
  assert.equal(refunded.revoked, true);
  const left = await readToken(env.TOKEN_PUBLIC, refunded.token);
  assert.deepEqual([left.kind, left.device, left.started], ['trial', device, started]);
});

test('only a whole refund or a chargeback takes a Paddle licence away', async () => {
  const env = environment();
  const { key } = await buy(env);
  const entry = (action, kind, total, type = 'partial') => ({ transaction_id: orderFor(env).id, status: 'approved', action, type, items: [{ type: kind }], totals: { total } });
  const cases = [
    [[entry('refund', 'tax', '83')], 200],
    [[entry('refund', 'partial', '200')], 200],
    [[entry('refund', 'tax', '83'), entry('refund', 'full', '416')], 403],
    [[entry('refund', 'partial', '200'), entry('refund', 'partial', '299')], 403],
    [[entry('credit', 'partial', '499', 'full')], 403],
    [[entry('chargeback', 'partial', '100')], 403],
  ];
  for (const [adjustments, status] of cases) {
    later(env, 4000);
    assert.equal((await call(env, '/api/activate', { device, key }, provider(env, { adjustments }))).status, status, JSON.stringify(adjustments));
  }
});

test('a Google Play purchase becomes the same key each time and follows its refund', async () => {
  const env = environment();
  const receipt = 'token.' + 'x'.repeat(40);
  const claimed = await call(env, '/api/claim', { provider: 'google', receipt }, provider(env));
  assert.equal(readKey(claimed.key), claimed.key);
  assert.equal((await call(env, '/api/claim', { provider: 'google', receipt }, provider(env))).key, claimed.key);
  const { token } = await call(env, '/api/activate', { device, key: claimed.key }, provider(env));
  later(env, 4000);
  assert.equal((await call(env, '/api/refresh', { device, token }, provider(env, { google: { purchaseState: 1 } }))).status, 403);
  for (const [google, status] of [[{ purchaseState: 2 }, 409], [{ purchaseState: 1 }, 403], [{ purchaseState: 0, refundableQuantity: 0 }, 403], [null, 403]]) {
    assert.equal((await call(environment(), '/api/claim', { provider: 'google', receipt }, provider(env, { google }))).status, status);
  }
  await assert.rejects(call(environment({ GOOGLE_SERVICE_ACCOUNT: undefined }), '/api/claim', { provider: 'google', receipt }, provider(env)));
  assert.equal((await call(env, '/api/claim', { provider: 'google', receipt: '../x' })).status, 400);
  assert.equal((await call(env, '/api/claim', { provider: 'steam', receipt })).status, 400);
});

test('a device shows a code and gets unlocked from another one', async () => {
  const env = environment();
  const { key } = await buy(env);
  const { code, secret } = await call(env, '/api/pair', { device });
  assert.equal(readCode(code), code);
  assert.equal((await call(env, '/api/pair/poll', { device, secret })).status, 202);
  assert.equal((await call(env, '/api/approve', { code, key: 'NG-0000-0000-0000-0000' })).status, 403);
  assert.equal((await call(env, '/api/approve', { code: '0000-0000', key }, provider(env))).status, 404);
  assert.equal((await call(env, '/api/approve', { code: code.toLowerCase(), key }, provider(env))).status, 200);
  assert.equal((await call(env, '/api/pair/poll', { device: other, secret })).status, 410);
  const { token } = await call(env, '/api/pair/poll', { device, secret });
  assert.equal((await read(env, token)).kind, 'owned');
  assert.equal((await call(env, '/api/pair/poll', { device, secret })).status, 410);
  const late = await call(env, '/api/pair', { device });
  env.DB.raw.exec('UPDATE pairings SET expires = 1');
  assert.equal((await call(env, '/api/approve', { code: late.code, key }, provider(env))).status, 404);
  assert.equal((await call(env, '/api/pair/poll', { device, secret: late.secret })).status, 410);
});

test('a lost key goes only to the buyer, with the same answer for everyone', async () => {
  const env = environment();
  const { key } = await buy(env);
  const mails = [];
  const send = provider(env, { mails });
  const answers = [await call(env, '/api/recover', { email: ' Buyer@Example.invalid ', lang: 'fr' }, send), await call(env, '/api/recover', { email: 'nobody@example.invalid' }, send)];
  assert.deepEqual(answers[0], answers[1]);
  assert.equal(mails.length, 1);
  assert.equal(mails[0].subject, 'Votre licence Nightglass');
  assert.ok(mails[0].text.includes(key));
  await call(env, '/api/recover', { email: 'buyer@example.invalid' }, send);
  assert.equal(mails.length, 1);
  for (const email of ['', 'x', 'a@b.co,c@d.co', 5]) assert.equal((await call(env, '/api/recover', { email })).status, 400);
});

test('App Store purchases need a chain that ends at the pinned root', async t => {
  const dir = mkdtempSync(join(tmpdir(), 'nightglass-apple-'));
  t.after(() => rmSync(dir, { recursive: true }));
  const openssl = (...args) => execFileSync('openssl', args, { cwd: dir, stdio: 'pipe' });
  writeFileSync(join(dir, 'ca.ext'), 'basicConstraints=critical,CA:TRUE\n1.2.840.113635.100.6.2.1=DER:0500');
  writeFileSync(join(dir, 'plain-ca.ext'), 'basicConstraints=critical,CA:TRUE');
  writeFileSync(join(dir, 'leaf.ext'), '1.2.840.113635.100.6.11.1=DER:0500');
  writeFileSync(join(dir, 'pay.ext'), '1.2.840.113635.100.6.32=DER:0500');
  const names = ['root', 'middle', 'leaf', 'pay', 'plain', 'below'];
  for (const name of names) openssl('ecparam', '-name', 'prime256v1', '-genkey', '-noout', '-out', name + '.key');
  openssl('req', '-x509', '-new', '-key', 'root.key', '-subj', '/CN=root', '-days', '2', '-out', 'root.pem');
  for (const [name, parent, extra] of [
    ['middle', 'root', ['-extfile', 'ca.ext']], ['leaf', 'middle', ['-extfile', 'leaf.ext']], ['pay', 'middle', ['-extfile', 'pay.ext']],
    ['plain', 'root', ['-extfile', 'plain-ca.ext']], ['below', 'plain', ['-extfile', 'leaf.ext']],
  ]) {
    openssl('req', '-new', '-key', name + '.key', '-subj', '/CN=' + name, '-out', name + '.csr');
    openssl('x509', '-req', '-in', name + '.csr', '-CA', parent + '.pem', '-CAkey', parent + '.key', '-CAcreateserial', '-days', '2', '-out', name + '.pem', ...extra);
  }
  const certs = Object.fromEntries(names.map(name => [name, new X509Certificate(readFileSync(join(dir, name + '.pem')))]));
  const x5c = { smuggled: Buffer.concat([certs.leaf.raw, Buffer.from('\n' + certs.pay)]).toString('base64') };
  const jws = (payload, chain = ['leaf', 'middle', 'root'], signer = chain[0]) => {
    const text = encode(JSON.stringify({ alg: 'ES256', x5c: chain.map(name => x5c[name] ?? certs[name].raw.toString('base64')) })) + '.' + encode(JSON.stringify(payload));
    return text + '.' + encode(sign('sha256', Buffer.from(text), { key: readFileSync(join(dir, signer + '.key')), dsaEncoding: 'ieee-p1363' }));
  };
  const env = environment({ APPLE_ROOT: certs.root.fingerprint256 });
  const purchase = { bundleId: 'dev.marcdown.nightglass', productId: 'dev.marcdown.nightglass.mac.playback', type: 'Non-Consumable', environment: 'Sandbox', originalTransactionId: '20001' };
  const receipt = jws(purchase);
  const { key } = await call(env, '/api/claim', { provider: 'apple', receipt });
  assert.equal(readKey(key), key);
  assert.equal((await call(env, '/api/activate', { device, key })).status, 200);
  const forged = receipt.split('.');
  forged[1] = encode(JSON.stringify({ ...purchase, originalTransactionId: '7' }));
  for (const bad of [forged.join('.'), jws({ ...purchase, bundleId: 'other' }), jws({ ...purchase, productId: 'dev.marcdown.nightglass.mac.trial' }), jws(purchase, ['pay', 'middle', 'root']), jws(purchase, ['below', 'plain', 'root']), jws(purchase, ['smuggled', 'middle', 'root'], 'pay'), 'x.y.z', 4]) {
    assert.equal((await call(env, '/api/claim', { provider: 'apple', receipt: bad })).status, 403);
  }
  assert.equal((await call(environment(), '/api/claim', { provider: 'apple', receipt })).status, 403);
  assert.equal((await call(env, '/api/apple', { signedPayload: 'x' })).status, 401);
  const fake = jws({ notificationType: 'REFUND', data: { signedTransactionInfo: receipt } }, ['pay', 'middle', 'root']);
  assert.equal((await call(env, '/api/apple', { signedPayload: fake })).status, 401);
  const notice = notificationType => ({ signedPayload: jws({ notificationType, data: { signedTransactionInfo: receipt } }) });
  assert.equal((await call(env, '/api/apple', notice('REFUND'))).status, 200);
  assert.equal((await call(env, '/api/activate', { device, key })).status, 403);
  assert.equal((await call(env, '/api/claim', { provider: 'apple', receipt })).status, 403);
  await call(env, '/api/apple', notice('REFUND_REVERSED'));
  assert.equal((await call(env, '/api/activate', { device, key })).status, 200);
});

test('the time comes without naming a device', async () => {
  const { status, at } = await call(environment(), '/api/time', {});
  assert.equal(status, 200);
  assert.ok(Math.abs(at - now()) <= 1);
});

test('keys differ by provider and an unexpected failure stays a 503', async () => {
  assert.notEqual(await licenseKey('s', 'paddle', '1'), await licenseKey('s', 'google', '1'));
  const env = environment({ DB: { prepare: () => { throw new Error('down'); } } });
  const quiet = console.error;
  console.error = () => {};
  try {
    const response = await worker.fetch(new Request(base + '/api/trial', { method: 'POST', body: JSON.stringify({ device }) }), env, { waitUntil() {} });
    assert.equal(response.status, 503);
  } finally {
    console.error = quiet;
  }
});

test('only a successful unlock marks an existing trial, including an approved TV pairing', async () => {
  const env = environment();
  const flag = id => env.DB.raw.prepare('SELECT unlocked FROM trials WHERE device=?').get(id)?.unlocked;
  const { key } = await buy(env);
  await call(env, '/api/trial', { device });
  await call(env, '/api/activate', { device, key: 'oops' });
  assert.equal(flag(device), 0);
  await call(env, '/api/activate', { device, key });
  await call(env, '/api/trial', { device });
  assert.equal(flag(device), 1);
  await call(env, '/api/activate', { device: other, key });
  assert.equal(flag(other), undefined);
  env.DB.raw.prepare('INSERT INTO trials (device,started) VALUES (?,?)').run(other, now());
  const { code, secret } = await call(env, '/api/pair', { device: other });
  await call(env, '/api/approve', { code, key });
  assert.equal(flag(other), null);
  const poll = await call(env, '/api/pair/poll', { device: other, secret });
  assert.equal(poll.status, 200);
  assert.equal(flag(other), 1);
});

test('gift revocation survives the hourly check without a store request', async () => {
  const env = environment();
  const key = await licenseKey(env.LICENSE_SECRET, 'gift', 'friend-01');
  env.DB.raw.prepare("INSERT INTO licenses (digest,provider,reference,created) VALUES (?,'gift','friend-01',?)")
    .run(await sha256(key), now());
  const { token } = await call(env, '/api/activate', { device, key });
  assert.equal((await read(env, token)).kind, 'owned');
  env.DB.raw.exec('UPDATE licenses SET revoked=1, checked=0');
  assert.equal((await call(env, '/api/activate', { device, key })).status, 403);
  assert.equal((await call(env, '/api/refresh', { device, token })).status, 403);
});

test('a transient trial write failure is retried without blocking the license', async () => {
  const env = environment();
  const { key } = await buy(env);
  await call(env, '/api/trial', { device });
  const prepare = env.DB.prepare;
  let attempts = 0;
  env.DB.prepare = sql => {
    if (sql.startsWith('UPDATE trials SET unlocked') && ++attempts === 1) throw Error('Temporary outage');
    return prepare(sql);
  };
  const { token } = await call(env, '/api/activate', { device, key });
  assert.equal((await read(env, token)).kind, 'owned');
  assert.equal(attempts, 2);
  assert.equal(env.DB.raw.prepare('SELECT unlocked FROM trials').get().unlocked, 1);
});
