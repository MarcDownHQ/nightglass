export const bytes = (value) => new TextEncoder().encode(value);
export const hex = (buffer) => Array.from(new Uint8Array(buffer), b => b.toString(16).padStart(2, '0')).join('');
export const unhex = (value) => Uint8Array.from(value.match(/../g), b => parseInt(b, 16));
export const sha256 = async (value) => hex(await crypto.subtle.digest('SHA-256', bytes(value)));
export const hmac = (secret) =>
  crypto.subtle.importKey('raw', bytes(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);

export const encode = (value) =>
  btoa(String.fromCharCode(...(typeof value === 'string' ? bytes(value) : new Uint8Array(value))))
    .replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
export const decode = (value) => Uint8Array.from(atob(value.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));

const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
const symbols = (data, length) => {
  let bits = 0n;
  for (const byte of data) bits = (bits << 8n) | BigInt(byte);
  let text = '';
  for (let i = 0; i < length; i++, bits >>= 5n) text = ALPHABET[Number(bits & 31n)] + text;
  return text;
};
const group = (text) => text.match(/.{4}/g).join('-');
const canonical = (text) => text.toUpperCase().replace(/[^0-9A-Z]/g, '').replace(/O/g, '0').replace(/[IL]/g, '1');

export async function licenseKey(secret, provider, reference) {
  const mark = await crypto.subtle.sign('HMAC', await hmac(secret), bytes(`nightglass:${provider}:${reference}`));
  return 'NG-' + group(symbols(new Uint8Array(mark).slice(0, 10), 16));
}

export function readKey(text) {
  const body = typeof text === 'string' && text.length <= 64 ? canonical(text).replace(/^NG/, '') : '';
  return /^[0-9A-HJKMNP-TV-Z]{16}$/.test(body) ? 'NG-' + group(body) : null;
}

export const pairingCode = () => group(symbols(crypto.getRandomValues(new Uint8Array(5)), 8));
export function readCode(text) {
  const body = typeof text === 'string' && text.length <= 32 ? canonical(text) : '';
  return /^[0-9A-HJKMNP-TV-Z]{8}$/.test(body) ? group(body) : null;
}

export async function signToken(privateKey, payload) {
  const key = await crypto.subtle.importKey('pkcs8', decode(privateKey), 'Ed25519', false, ['sign']);
  const body = encode(JSON.stringify(payload));
  return body + '.' + encode(await crypto.subtle.sign('Ed25519', key, bytes(body)));
}

export async function readToken(publicKey, token) {
  const [body, signature, extra] = typeof token === 'string' ? token.split('.') : [];
  if (!body || !signature || extra !== undefined) return null;
  try {
    const key = await crypto.subtle.importKey('raw', decode(publicKey), 'Ed25519', false, ['verify']);
    if (!await crypto.subtle.verify('Ed25519', key, decode(signature), bytes(body))) return null;
    return JSON.parse(new TextDecoder().decode(decode(body)));
  } catch {
    return null;
  }
}
