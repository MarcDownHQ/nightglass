const bytes = (value) => new TextEncoder().encode(value);
const hex = (buffer) => Array.from(new Uint8Array(buffer), b => b.toString(16).padStart(2, '0')).join('');
const unhex = (value) => Uint8Array.from(value.match(/../g), b => parseInt(b, 16));
const mac = (secret) => crypto.subtle.importKey('raw', bytes(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);
const reply = (status, body = '', type = 'text/plain') => new Response(body, {
  status, headers: { 'Content-Type': type + '; charset=utf-8', 'Cache-Control': 'no-store', 'X-Robots-Tag': 'noindex' },
});

async function authentic(request, body, secret) {
  const values = (request.headers.get('Paddle-Signature') ?? '').split(';').map(s => s.trim());
  const ts = values.find(s => /^ts=\d+$/.test(s))?.slice(3);
  if (!ts || Math.abs(Date.now() / 1000 - Number(ts)) > 5) return false;
  const key = await mac(secret);
  for (const header of values) {
    if (/^h1=[0-9a-f]{64}$/.test(header) &&
        await crypto.subtle.verify('HMAC', key, unhex(header.slice(3)), bytes(ts + ':' + body))) return true;
  }
  return false;
}

function matches(order, price) {
  return order?.status === 'completed' && order.items?.length === 1 && order.items[0].quantity === 1 &&
    order.items[0].price?.id === price && order.items[0].price.billing_cycle === null && !order.subscription_id;
}

function checkout(env, sandbox) {
  return reply(200, `<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Nightglass for Mac</title>
<style>body{color:#eef1f7;background:#090b10;font:17px/1.5 system-ui;margin:0}main{max-width:480px;margin:12vh auto;padding:24px}
button{background:#8fa8ff;border:none;color:#090b10;font:inherit;font-weight:650;padding:12px 20px;border-radius:12px;cursor:pointer}
a{color:#8fa8ff}small{display:block;color:#c5cbd7;margin:24px 0}</style>
<main><img src="/favicon.svg" width="48" alt=""><h1>Nightglass for Mac</h1>
<p>Unlock playback forever on the direct Mac download. Bring your own TV source. No subscription or automatic renewal.</p>
<p>The license key will be sent to your checkout email. Enter it in Settings → Playback access.</p>
<button id="buy" disabled>${sandbox ? 'Test checkout' : 'Buy once · €4.99'}</button>
<p id="message" role="status"></p><small>For the direct download only. Mac App Store and Google Play purchases are separate.</small>
<a href="/privacy/">Privacy</a> · <a href="mailto:support@marcdown.dev">Support</a></main>
<script src="https://cdn.paddle.com/paddle/v2/paddle.js"></script><script>
const buy = document.querySelector('#buy');
${sandbox ? 'Paddle.Environment.set("sandbox");' : ''}
Paddle.Initialize({token:"${env.PADDLE_TOKEN}",eventCallback(event){
 if(event.name==='checkout.completed'){buy.disabled=true;document.querySelector('#message').textContent="Payment received. Check your email for your license key."}
}});
buy.onclick=()=>Paddle.Checkout.open({items:[{priceId:"${env.PADDLE_PRICE}",quantity:1}]});
buy.disabled=false;
</script></html>`, 'text/html');
}

async function handle(request, env, send) {
  const { pathname, hostname } = new URL(request.url);
  if (!pathname.startsWith('/mac/')) return reply(404, 'Not found');
  const sandbox = env.MAC_SALES === 'sandbox';
  const expected = sandbox ? 'nightglass-sandbox.marcdown.dev' : 'nightglass.marcdown.dev';
  if ((!sandbox && env.MAC_SALES !== 'live') || hostname !== expected ||
      !/^pri_[a-z0-9]{26}$/.test(env.PADDLE_PRICE) || !env.PADDLE_TOKEN?.startsWith(sandbox ? 'test_' : 'live_') ||
      !/^[a-zA-Z0-9_-]+$/.test(env.PADDLE_TOKEN) || !env.PADDLE_API_KEY || !env.PADDLE_WEBHOOK_SECRET ||
      !(env.LICENSE_SECRET?.length >= 32) || !env.RESEND_API_KEY || (sandbox && !env.TEST_RECIPIENT)) return reply(503, 'Sales unavailable');
  if (pathname === '/mac/checkout' && request.method === 'GET') return checkout(env, sandbox);
  const issue = pathname === '/mac/webhook';
  if ((!issue && pathname !== '/mac/validate') || request.method !== 'POST') return reply(404);
  const body = await request.text();
  if (body.length > (issue ? 262144 : 256)) return reply(413);
  const issuer = await mac(env.LICENSE_SECRET);
  const payload = id => bytes('nightglass-mac:' + env.MAC_SALES + ':' + id);
  const invalid = () => reply(403, 'invalid');
  let id;
  if (issue) {
    if (!await authentic(request, body, env.PADDLE_WEBHOOK_SECRET)) return reply(401);
    const event = JSON.parse(body);
    if (event.event_type !== 'transaction.completed' || !matches(event.data, env.PADDLE_PRICE)) return reply(200);
    id = event.data.id;
    if (!/^txn_[a-z0-9]{26}$/.test(id)) return reply(400);
  } else {
    const match = /^NG1\.(txn_[a-z0-9]{26})\.([0-9a-f]{64})$/.exec(JSON.parse(body).key);
    if (!match || !await crypto.subtle.verify('HMAC', issuer, unhex(match[2]), payload(match[1]))) return invalid();
    id = match[1];
  }
  const api = sandbox ? 'https://sandbox-api.paddle.com' : 'https://api.paddle.com';
  const response = await send(api + '/transactions/' + id + '?include=' + (issue ? 'customer,adjustments' : 'adjustments'), {
    headers: { Authorization: 'Bearer ' + env.PADDLE_API_KEY, 'Paddle-Version': '1' },
  });
  if (!response.ok) return reply(503);
  const { data } = await response.json();
  if (data?.id !== id || !matches(data, env.PADDLE_PRICE)) return reply(503);
  const revoked = data.adjustments?.some(a => a.status === 'approved' && ['refund', 'chargeback', 'credit'].includes(a.action));
  if (revoked) return issue ? reply(200) : invalid();
  if (!issue) return reply(200, JSON.stringify({ product: 'nightglass-mac' }), 'application/json');
  const to = sandbox ? env.TEST_RECIPIENT : data.customer?.email;
  if (!to) return reply(503);
  const key = 'NG1.' + id + '.' + hex(await crypto.subtle.sign('HMAC', issuer, payload(id)));
  const email = await send('https://api.resend.com/emails', {
    method: 'POST',
    headers: { Authorization: 'Bearer ' + env.RESEND_API_KEY, 'Content-Type': 'application/json', 'Idempotency-Key': 'nightglass/' + id },
    body: JSON.stringify({
      from: 'Nightglass <support@marcdown.dev>', to: [to], subject: 'Your Nightglass for Mac license',
      text: 'Thank you for buying Nightglass for Mac. In the direct download, open Settings → Playback access and enter this key:\n\n' +
        key + '\n\nKeep this email for reinstalls. For help, contact support@marcdown.dev.',
    }),
  });
  return reply(email.ok ? 200 : 503);
}

export default {
  async fetch(request, env) {
    try {
      return await handle(request, env, fetch);
    } catch {
      return reply(503);
    }
  },
};
export { handle };
