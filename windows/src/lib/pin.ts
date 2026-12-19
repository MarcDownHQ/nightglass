const encoder = new TextEncoder();
const hex = (bytes: ArrayBuffer) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');

export async function encodePin(pin: string, salt = crypto.getRandomValues(new Uint8Array(16))) {
  const key = await crypto.subtle.importKey('raw', encoder.encode(pin), 'PBKDF2', false, ['deriveBits']);
  const digest = await crypto.subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', iterations: 600_000, salt }, key, 256);
  return `v1:${hex(salt.buffer)}:${hex(digest)}`;
}

export async function verifyPin(pin: string, saved: string) {
  if (/^[0-9a-f]{64}$/.test(saved)) {
    const digest = await crypto.subtle.digest('SHA-256', encoder.encode(`nightglass:${pin}`));
    return hex(digest) === saved ? await encodePin(pin) : null;
  }
  const match = /^v1:([0-9a-f]{32}):[0-9a-f]{64}$/.exec(saved);
  if (!match) return null;
  const salt = Uint8Array.from(match[1].match(/../g)!, (byte) => Number.parseInt(byte, 16));
  return (await encodePin(pin, salt)) === saved ? saved : null;
}

export function pinAttempts(value: unknown) {
  if (value && typeof value === 'object' && 'failures' in value && 'retryAt' in value) {
    const { failures, retryAt } = value;
    if (typeof failures === 'number' && Number.isSafeInteger(failures) && failures >= 0 &&
        typeof retryAt === 'number' && Number.isSafeInteger(retryAt) && retryAt >= 0) {
      return { failures, retryAt };
    }
  }
  return { failures: 0, retryAt: 0 };
}
