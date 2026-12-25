import { X509Certificate } from 'node:crypto';
import { bytes, decode, encode } from './signing.mjs';

export class Unavailable extends Error {}

const PACKAGE = 'dev.marcdown.nightglass';
const GOOGLE_PRODUCT = 'nightglass_tv_unlock';
const APPLE_PRODUCTS = ['dev.marcdown.nightglass.mac.playback', 'dev.marcdown.nightglass.playback'];
const APPLE_ROOT = '63:34:3A:BF:B8:9A:6A:03:EB:B5:7E:9B:3F:5F:A7:BE:7C:4F:5C:75:6F:30:17:B3:A8:C4:88:C3:65:3E:91:79';

const APPLE_SIGNS_RECEIPTS = '2a864886f76364060b01';
const APPLE_ISSUES_SIGNERS = '2a864886f76364060201';

const list = (text) => (text ?? '').split(',').map(value => value.trim()).filter(Boolean);
export const paddlePrices = (env) => [env.PADDLE_PRICE, ...list(env.PADDLE_PREVIOUS_PRICES)];

export function paddleOrder(order, prices) {
  return order?.status === 'completed' && order.items?.length === 1 && order.items[0].quantity === 1 &&
    prices.includes(order.items[0].price?.id) && order.items[0].price.billing_cycle === null && !order.subscription_id;
}

export async function paddle(env, send, path) {
  const api = env.SALES === 'sandbox' ? 'https://sandbox-api.paddle.com' : 'https://api.paddle.com';
  const response = await send(api + path, { headers: { Authorization: 'Bearer ' + env.PADDLE_API_KEY, 'Paddle-Version': '1' } });
  if (!response.ok) throw new Unavailable('paddle ' + response.status);
  return (await response.json()).data;
}

async function paddleStatus(env, send, id) {
  const order = await paddle(env, send, '/transactions/' + id);
  if (order?.id !== id || !paddleOrder(order, paddlePrices(env))) throw new Unavailable('paddle order');
  const refunds = await paddle(env, send, `/adjustments?transaction_id=${id}&status=approved&action=refund,credit,chargeback&per_page=50`);
  if (!Array.isArray(refunds)) throw new Unavailable('paddle adjustments');
  if (refunds.some(entry => entry?.transaction_id !== id || entry.status !== 'approved' || !['refund', 'credit', 'chargeback'].includes(entry.action))) {
    throw new Unavailable('paddle adjustment');
  }
  const whole = refunds.some(entry => entry.action === 'chargeback' || entry.type === 'full' || entry.items?.some(item => item.type === 'full'));
  const returned = refunds.reduce((sum, entry) => sum + Number(entry.totals?.total), 0);
  return whole || (returned > 0 && returned >= Number(order.details?.totals?.total)) ? 'revoked' : 'active';
}

async function googleToken(env, send) {
  let account;
  try { account = JSON.parse(env.GOOGLE_SERVICE_ACCOUNT); } catch { throw new Unavailable('google account'); }
  const now = Math.floor(Date.now() / 1000);
  const claim = encode(JSON.stringify({ alg: 'RS256', typ: 'JWT' })) + '.' + encode(JSON.stringify({
    iss: account.client_email, scope: 'https://www.googleapis.com/auth/androidpublisher',
    aud: 'https://oauth2.googleapis.com/token', iat: now, exp: now + 600,
  }));
  const der = decode(account.private_key.replace(/-----[^-]+-----|\s/g, ''));
  const key = await crypto.subtle.importKey('pkcs8', der, { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, false, ['sign']);
  const assertion = claim + '.' + encode(await crypto.subtle.sign('RSASSA-PKCS1-v1_5', key, bytes(claim)));
  const response = await send('https://oauth2.googleapis.com/token', {
    method: 'POST', body: new URLSearchParams({ grant_type: 'urn:ietf:params:oauth:grant-type:jwt-bearer', assertion }),
  });
  if (!response.ok) throw new Unavailable('google token');
  return (await response.json()).access_token;
}

async function googleStatus(env, send, token) {
  const access = await googleToken(env, send);
  const response = await send('https://androidpublisher.googleapis.com/androidpublisher/v3/applications/' + PACKAGE +
    '/purchases/products/' + GOOGLE_PRODUCT + '/tokens/' + encodeURIComponent(token), { headers: { Authorization: 'Bearer ' + access } });
  if ([400, 404, 410].includes(response.status)) return 'revoked';
  if (!response.ok) throw new Unavailable('google purchase');
  const purchase = await response.json();
  if (purchase.purchaseState === 2) return 'pending';
  const test = purchase.purchaseType === 0 && env.SALES !== 'sandbox';
  return purchase.purchaseState === 0 && purchase.refundableQuantity !== 0 && !test ? 'active' : 'revoked';
}

function* children(der, start, end) {
  while (start < end) {
    let size = der[start + 1];
    let at = start + 2;
    if (size > 127) {
      const count = size - 128;
      size = 0;
      for (const stop = at + count; at < stop; at++) size = size * 256 + der[at];
    }
    if (!(at + size <= end)) throw new Error('DER');
    yield { tag: der[start], start: at, end: at + size };
    start = at + size;
  }
}

function hasExtension(der, id) {
  const open = ({ start, end }) => [...children(der, start, end)];
  const [certificate] = children(der, 0, der.length);
  const extensions = open(open(certificate)[0]).find(part => part.tag === 0xa3);
  return !!extensions && open(open(extensions)[0]).some(extension => {
    const [name] = open(extension);
    return name.tag === 6 && Buffer.from(der.subarray(name.start, name.end)).toString('hex') === id;
  });
}

/** Checks an App Store JWS against Apple's pinned root and returns its payload, or null. */
export async function appleSigned(jws, root = APPLE_ROOT) {
  try {
    const [head, body, signature] = jws.split('.');
    const { alg, x5c } = JSON.parse(new TextDecoder().decode(decode(head)));
    if (alg !== 'ES256' || x5c?.length !== 3) return null;
    const ders = x5c.map(decode);
    const chain = ders.map(der => new X509Certificate(der));
    const now = Date.now();
    if (chain[2].fingerprint256 !== root) return null;
    if (chain.some(cert => now < Date.parse(cert.validFrom) || now > Date.parse(cert.validTo))) return null;
    if (!chain[0].verify(chain[1].publicKey) || !chain[1].verify(chain[2].publicKey) || !chain[1].ca) return null;
    if (!hasExtension(ders[0], APPLE_SIGNS_RECEIPTS) || !hasExtension(ders[1], APPLE_ISSUES_SIGNERS)) return null;
    const spki = chain[0].publicKey.export({ type: 'spki', format: 'der' });
    const key = await crypto.subtle.importKey('spki', spki, { name: 'ECDSA', namedCurve: 'P-256' }, false, ['verify']);
    const valid = await crypto.subtle.verify({ name: 'ECDSA', hash: 'SHA-256' }, key, decode(signature), bytes(head + '.' + body));
    return valid ? JSON.parse(new TextDecoder().decode(decode(body))) : null;
  } catch {
    return null;
  }
}

export async function applePurchase(env, jws) {
  const purchase = await appleSigned(jws, env.APPLE_ROOT);
  const environments = env.SALES === 'sandbox' ? ['Sandbox', 'Production'] : ['Production'];
  if (purchase?.bundleId !== PACKAGE || !APPLE_PRODUCTS.includes(purchase.productId) ||
      purchase.type !== 'Non-Consumable' || !environments.includes(purchase.environment) ||
      !/^\d{1,32}$/.test(purchase.originalTransactionId)) return null;
  return { reference: purchase.originalTransactionId, revoked: !!purchase.revocationDate };
}

/** Apple reports refunds through /api/apple, so there is nothing to ask for here. */
export function status(env, send, provider, reference) {
  if (provider === 'paddle') return paddleStatus(env, send, reference);
  if (provider === 'google') return googleStatus(env, send, reference);
  return Promise.resolve('active');
}
