import { buyPage } from './buy.mjs';
import { applePurchase, appleSigned, paddle, paddleOrder, paddlePrices, status, Unavailable } from './providers.mjs';
import { bytes, hmac, hex, licenseKey, pairingCode, readCode, readKey, readToken, sha256, signToken, unhex } from './signing.mjs';

const HOUR = 3600;
const PAIRING = 900;
const DEVICE = /^[0-9a-f]{64}$/;
const headers = { 'Cache-Control': 'no-store', 'X-Robots-Tag': 'noindex' };
const reply = (code, body = {}) => Response.json(body, { status: code, headers });
const refuse = (code, error) => reply(code, { error });
const clock = () => Math.floor(Date.now() / 1000);

async function authentic(request, body, secret) {
  const values = (request.headers.get('Paddle-Signature') ?? '').split(';').map(s => s.trim());
  const ts = values.find(s => /^ts=\d+$/.test(s))?.slice(3);
  if (!ts || Math.abs(Date.now() / 1000 - Number(ts)) > 5) return false;
  const key = await hmac(secret);
  for (const header of values) {
    if (/^h1=[0-9a-f]{64}$/.test(header) &&
        await crypto.subtle.verify('HMAC', key, unhex(header.slice(3)), bytes(ts + ':' + body))) return true;
  }
  return false;
}

async function readBody(request, limit) {
  if (Number(request.headers.get('Content-Length')) > limit) return null;
  const reader = request.body?.getReader();
  if (!reader) return '';
  const decoder = new TextDecoder();
  let body = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return body + decoder.decode();
    limit -= value.byteLength;
    if (limit < 0) {
      await reader.cancel();
      return null;
    }
    body += decoder.decode(value, { stream: true });
  }
}

async function register(env, provider, reference) {
  const key = await licenseKey(env.LICENSE_SECRET, provider, reference);
  const digest = await sha256(key);
  await env.DB.prepare('INSERT INTO licenses (digest, provider, reference, created) VALUES (?, ?, ?, ?) ON CONFLICT DO NOTHING')
    .bind(digest, provider, reference, clock()).run();
  return { key, digest };
}

const find = (env, digest) => env.DB.prepare('SELECT * FROM licenses WHERE digest = ?').bind(digest).first();

async function settle(env, digest, state) {
  await env.DB.prepare('UPDATE licenses SET checked = ?, revoked = ? WHERE digest = ?').bind(clock(), state === 'active' ? 0 : 1, digest).run();
}

/** False only when the provider says the purchase is gone: an unreachable provider never takes a licence away. */
async function valid(env, send, license) {
  if (!license) return false;
  if (clock() - license.checked < HOUR) return !license.revoked;
  if (license.provider === 'apple' || license.provider === 'gift') return !license.revoked;
  try {
    const state = await status(env, send, license.provider, license.reference);
    await settle(env, license.digest, state);
    return state === 'active';
  } catch (error) {
    if (!(error instanceof Unavailable)) console.error('license check', error);
    return !license.revoked;
  }
}

const trialToken = (env, device, started) => signToken(env.TOKEN_KEY, { v: 1, kind: 'trial', device, started, at: clock() });
const ownedToken = (env, device, license) => signToken(env.TOKEN_KEY, { v: 1, kind: 'owned', device, license, at: clock() });

async function trial({ env, input, later = () => {} }) {
  const now = clock();
  later(env.DB.prepare('DELETE FROM recoveries WHERE at < ?').bind(now - HOUR).run());
  const claimed = Number.isInteger(input.started) && input.started > 0 && input.started < now ? input.started : now;
  await env.DB.prepare('INSERT INTO trials (device, started, unlocked) VALUES (?, ?, 0) ON CONFLICT (device) DO UPDATE SET started = MIN(started, excluded.started)')
    .bind(input.device, claimed).run();
  const { started } = await env.DB.prepare('SELECT started FROM trials WHERE device = ?').bind(input.device).first();
  return reply(200, { token: await trialToken(env, input.device, started) });
}

async function unlock(env, device, digest, later) {
  const token = await ownedToken(env, device, digest);
  const mark = async () => env.DB.prepare('UPDATE trials SET unlocked = 1 WHERE device = ? AND unlocked IS NOT 1')
    .bind(device).run();
  later(mark().catch(mark).catch(() => console.error('Trial update failed')));
  return reply(200, { token });
}

async function activate({ env, send, input, later }) {
  const key = readKey(input.key);
  const digest = key && await sha256(key);
  if (!digest || !await valid(env, send, await find(env, digest))) return refuse(403, 'invalid');
  return unlock(env, input.device, digest, later);
}

async function refresh({ env, send, input }) {
  const token = await readToken(env.TOKEN_PUBLIC, input.token);
  if (token?.v !== 1 || token.device !== input.device) return refuse(403, 'invalid');
  if (token.kind === 'trial') return trial({ env, input: { device: token.device, started: token.started } });
  if (!await valid(env, send, await find(env, token.license))) {
    const used = await env.DB.prepare('SELECT started FROM trials WHERE device = ?').bind(token.device).first();
    return used ? reply(200, { token: await trialToken(env, token.device, used.started), revoked: true }) : refuse(403, 'revoked');
  }
  return reply(200, { token: await ownedToken(env, token.device, token.license) });
}

async function claim({ env, send, input }) {
  if (input.provider === 'google') {
    if (typeof input.receipt !== 'string' || !/^[\w.-]{20,1000}$/.test(input.receipt)) return refuse(400, 'receipt');
    const state = await status(env, send, 'google', input.receipt);
    if (state !== 'active') return refuse(state === 'pending' ? 409 : 403, state);
    const { key, digest } = await register(env, 'google', input.receipt);
    await settle(env, digest, state);
    return reply(200, { key });
  }
  if (input.provider === 'apple') {
    const purchase = typeof input.receipt === 'string' && await applePurchase(env, input.receipt);
    if (!purchase) return refuse(403, 'invalid');
    const { key, digest } = await register(env, 'apple', purchase.reference);
    if (purchase.revoked) await settle(env, digest, 'revoked');
    return (await find(env, digest)).revoked ? refuse(403, 'revoked') : reply(200, { key });
  }
  return refuse(400, 'provider');
}

async function pair({ env, input }) {
  const now = clock();
  const code = pairingCode();
  const secret = hex(crypto.getRandomValues(new Uint8Array(32)));
  await env.DB.batch([
    env.DB.prepare('DELETE FROM pairings WHERE expires < ? OR device = ?').bind(now, input.device),
    env.DB.prepare('INSERT INTO pairings (code, secret, device, expires) VALUES (?, ?, ?, ?)')
      .bind(code, await sha256(secret), input.device, now + PAIRING),
  ]);
  return reply(200, { code, secret, expires: now + PAIRING });
}

async function poll({ env, input, later }) {
  if (typeof input.secret !== 'string' || !DEVICE.test(input.secret)) return refuse(400, 'secret');
  const secret = await sha256(input.secret);
  const row = await env.DB.prepare('SELECT * FROM pairings WHERE secret = ? AND device = ? AND expires >= ?')
    .bind(secret, input.device, clock()).first();
  if (!row) return refuse(410, 'expired');
  if (!row.license) return reply(202);
  await env.DB.prepare('DELETE FROM pairings WHERE secret = ?').bind(secret).run();
  return unlock(env, input.device, row.license, later);
}

async function approve({ env, send, input }) {
  const code = readCode(input.code);
  const key = readKey(input.key);
  if (!code) return refuse(404, 'code');
  const digest = key && await sha256(key);
  if (!digest || !await valid(env, send, await find(env, digest))) return refuse(403, 'invalid');
  const { meta } = await env.DB.prepare('UPDATE pairings SET license = ? WHERE code = ? AND license IS NULL AND expires >= ?')
    .bind(digest, code, clock()).run();
  return meta.changes ? reply(200) : refuse(404, 'code');
}

const site = (env) => 'https://nightglass' + (env.SALES === 'sandbox' ? '-sandbox' : '') + '.marcdown.dev';
const MAIL = {
  en: {
    subject: 'Your Nightglass license',
    text: (keys, root) => `Thank you for buying Nightglass. Your license key:\n\n${keys}\n\n` +
      'It unlocks Nightglass on your computers, phones and TVs. Open Settings → Playback access and enter it. ' +
      'If your device shows a code, enter that code and this key at ' + root + '/activate/\n\n' +
      'Keep this email for reinstalls. For help, contact support@marcdown.dev.',
  },
  fr: {
    subject: 'Votre licence Nightglass',
    text: (keys, root) => `Merci pour votre achat. Votre clé de licence Nightglass :\n\n${keys}\n\n` +
      'Elle débloque Nightglass sur vos ordinateurs, téléphones et TV. Ouvrez Réglages → Accès à la lecture et saisissez-la. ' +
      'Si votre appareil affiche un code, saisissez ce code et cette clé sur ' + root + '/fr/activate/\n\n' +
      'Conservez cet e-mail pour vos réinstallations. Besoin d’aide ? Écrivez à support@marcdown.dev.',
  },
};

async function mail(env, send, address, keys, lang, idempotency) {
  const to = env.SALES === 'sandbox' ? env.TEST_RECIPIENT : address;
  if (!to) throw new Unavailable('recipient');
  const words = MAIL[lang === 'fr' ? 'fr' : 'en'];
  const response = await send('https://api.resend.com/emails', {
    method: 'POST',
    headers: { Authorization: 'Bearer ' + env.RESEND_API_KEY, 'Content-Type': 'application/json', 'Idempotency-Key': idempotency },
    body: JSON.stringify({ from: `Nightglass <${env.MAIL_FROM ?? 'support@marcdown.dev'}>`, to: [to], subject: words.subject, text: words.text(keys.join('\n'), site(env)) }),
  });
  if (!response.ok) throw new Unavailable('mail');
}

async function webhook({ env, send, input }) {
  if (input.event_type !== 'transaction.completed' || !paddleOrder(input.data, paddlePrices(env))) return reply(200);
  const id = input.data.id;
  if (!/^txn_[a-z0-9]{26}$/.test(id)) return refuse(400, 'transaction');
  const { key, digest } = await register(env, 'paddle', id);
  if ((await find(env, digest)).sent) return reply(200);
  const state = await status(env, send, 'paddle', id);
  await settle(env, digest, state);
  if (state !== 'active') return reply(200);
  const order = await paddle(env, send, '/transactions/' + id + '?include=customer');
  await mail(env, send, order.customer?.email, [key], order.custom_data?.lang, 'nightglass/' + id);
  await env.DB.prepare('UPDATE licenses SET sent = 1 WHERE digest = ?').bind(digest).run();
  return reply(200);
}

async function resend(env, send, email, lang, window) {
  const customers = await paddle(env, send, '/customers?status=active,archived&email=' + encodeURIComponent(email));
  const ids = customers.map(customer => customer.id).filter(id => /^ctm_[a-z0-9]{26}$/.test(id));
  if (!ids.length) return;
  const orders = await paddle(env, send, `/transactions?customer_id=${ids.join(',')}&status=completed&per_page=30`);
  const keys = [];
  for (const order of orders.filter(order => paddleOrder(order, paddlePrices(env)))) {
    const { key, digest } = await register(env, 'paddle', order.id);
    if (await valid(env, send, await find(env, digest))) keys.push(key);
  }
  if (keys.length) await mail(env, send, email, keys, lang, `nightglass/recover/${await sha256(email)}/${window}`);
}

/** Answers the same whether or not the address bought anything, before looking it up. */
async function recover({ env, send, input, later }) {
  const email = typeof input.email === 'string' ? input.email.trim().toLowerCase() : '';
  if (email.length > 254 || !/^[^\s@,]+@[^\s@,]+\.[^\s@,]+$/.test(email)) return refuse(400, 'email');
  const now = clock();
  const who = hex(await crypto.subtle.sign('HMAC', await hmac(env.LICENSE_SECRET), bytes('recover:' + email)));
  const { meta } = await env.DB.prepare('INSERT INTO recoveries (who, at) VALUES (?1, ?2) ON CONFLICT (who) DO UPDATE SET at = ?2 WHERE at < ?3')
    .bind(who, now, now - 600).run();
  later(env.DB.prepare('DELETE FROM recoveries WHERE at < ?').bind(now - HOUR).run());
  if (meta.changes) later(resend(env, send, email, input.lang, now).catch(error => console.error('recover', error.message)));
  return reply(202);
}

async function apple({ env, input }) {
  const notice = await appleSigned(input.signedPayload, env.APPLE_ROOT);
  if (!notice) return refuse(401, 'signature');
  const purchase = notice.data?.signedTransactionInfo && await applePurchase(env, notice.data.signedTransactionInfo);
  if (!purchase) return reply(200);
  if (['REFUND', 'REVOKE', 'REFUND_REVERSED'].includes(notice.notificationType)) {
    const { digest } = await register(env, 'apple', purchase.reference);
    await settle(env, digest, notice.notificationType === 'REFUND_REVERSED' ? 'active' : 'revoked');
  }
  return reply(200);
}

const ROUTES = {
  '/api/time': { run: () => reply(200, { at: clock() }) },
  '/api/trial': { run: trial, device: true, limited: true },
  '/api/activate': { run: activate, device: true, limited: true },
  '/api/refresh': { run: refresh, device: true },
  '/api/claim': { run: claim, limited: true, size: 16384 },
  '/api/pair': { run: pair, device: true, limited: true },
  '/api/pair/poll': { run: poll, device: true },
  '/api/approve': { run: approve, limited: true },
  '/api/recover': { run: recover, limited: true, needs: ['PADDLE_API_KEY', 'RESEND_API_KEY'] },
  '/api/paddle': { run: webhook, paddle: true, size: 262144, needs: ['PADDLE_API_KEY', 'PADDLE_WEBHOOK_SECRET', 'RESEND_API_KEY'] },
  '/api/apple': { run: apple, size: 65536 },
};

function configured(env, hostname) {
  return 'https://' + hostname === site(env) && !!env.DB && !!env.TOKEN_KEY && !!env.TOKEN_PUBLIC && env.LICENSE_SECRET?.length >= 32;
}

async function handle(request, env, send, later = () => {}) {
  const { pathname, hostname, searchParams } = new URL(request.url);
  if (pathname === '/buy' && request.method === 'GET') return buyPage(env, ['sandbox', 'live'].includes(env.SALES) && configured(env, hostname), searchParams.get('lang'));
  const route = ROUTES[pathname];
  if (!route) return refuse(404, 'path');
  if (request.method !== 'POST') return refuse(405, 'method');
  const sandbox = env.SALES === 'sandbox';
  if (!configured(env, hostname) || (route.needs ?? []).some(name => !env[name]) ||
      (route.needs && (!paddlePrices(env).every(price => /^pri_[a-z0-9]{26}$/.test(price)) || (sandbox && !env.TEST_RECIPIENT)))) {
    return refuse(503, 'unavailable');
  }
  if (route.limited && env.LIMIT) {
    const { success } = await env.LIMIT.limit({ key: pathname + ':' + (request.headers.get('CF-Connecting-IP') ?? '') });
    if (!success) return refuse(429, 'busy');
  }
  const body = await readBody(request, route.size ?? 4096);
  if (body === null) return refuse(413, 'size');
  if (route.paddle && !await authentic(request, body, env.PADDLE_WEBHOOK_SECRET)) return refuse(401, 'signature');
  let input;
  try { input = JSON.parse(body); } catch { return refuse(400, 'json'); }
  if (!input || typeof input !== 'object' || Array.isArray(input)) return refuse(400, 'json');
  if (route.device && !(typeof input.device === 'string' && DEVICE.test(input.device))) return refuse(400, 'device');
  return route.run({ env, send, input, later });
}

export default {
  async fetch(request, env, context) {
    try {
      return await handle(request, env, fetch, work => context.waitUntil(work));
    } catch (error) {
      if (!(error instanceof Unavailable)) console.error(error);
      return refuse(503, 'unavailable');
    }
  },
};
export { handle };
