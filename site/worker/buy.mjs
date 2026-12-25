const WORDS = {
  en: {
    title: 'Unlock Nightglass', once: 'One payment of €4.99, tax included. No subscription.',
    lede: 'One license for your computers, phones and TVs. You need your own TV source.',
    key: 'We email your license key to the address you enter at checkout.',
    buy: 'Buy · €4.99', test: 'Test checkout', done: 'Payment received. Check your email for your license key.',
    failed: 'Checkout unavailable. Reload the page or contact support@marcdown.dev.', closed: 'Sales are not open yet.',
    lost: 'Find a license you already bought', terms: 'Terms', refunds: 'Refunds', privacy: 'Privacy', support: 'Support', root: '/',
  },
  fr: {
    title: 'Débloquer Nightglass', once: 'Un seul paiement de 4,99 €, taxes comprises. Sans abonnement.',
    lede: 'Une licence pour vos ordinateurs, téléphones et TV. Vous devez avoir votre propre source TV.',
    key: 'Nous envoyons la clé de licence à l’adresse indiquée lors du paiement.',
    buy: 'Acheter · 4,99 €', test: 'Paiement de test', done: 'Paiement reçu. La clé de licence arrive par e-mail.',
    failed: 'Paiement indisponible. Rechargez la page ou écrivez à support@marcdown.dev.', closed: 'Les ventes ne sont pas encore ouvertes.',
    lost: 'Retrouver une licence déjà achetée', terms: 'Conditions', refunds: 'Remboursements', privacy: 'Confidentialité', support: 'Assistance', root: '/fr/',
  },
};

export function buyPage(env, configured, language) {
  const lang = language === 'fr' ? 'fr' : 'en';
  const t = WORDS[lang];
  const sandbox = env.SALES === 'sandbox';
  const open = configured && !!env.PADDLE_API_KEY && !!env.PADDLE_WEBHOOK_SECRET && !!env.RESEND_API_KEY &&
    /^pri_[a-z0-9]{26}$/.test(env.PADDLE_PRICE) && env.PADDLE_TOKEN?.startsWith(sandbox ? 'test_' : 'live_') &&
    /^[a-zA-Z0-9_-]+$/.test(env.PADDLE_TOKEN);
  const script = `<script src="https://cdn.paddle.com/paddle/v2/paddle.js"></script><script>
const buy = document.querySelector('#buy');
const say = text => { document.querySelector('#message').textContent = text; };
const failed = () => say(${JSON.stringify(t.failed)});
try {
${sandbox ? 'Paddle.Environment.set("sandbox");' : ''}
Paddle.Initialize({token:"${env.PADDLE_TOKEN}",eventCallback(event){
 if(event.name==='checkout.error'||event.name==='checkout.payment.failed')failed();
 if(event.name==='checkout.completed'){buy.disabled=true;say(${JSON.stringify(t.done)})}
}});
buy.onclick=()=>{try{Paddle.Checkout.open({settings:{locale:"${lang}"},customData:{lang:"${lang}"},items:[{priceId:"${env.PADDLE_PRICE}",quantity:1}]});}catch{failed()}};
buy.disabled=false;
}catch{failed()}
</script>`;
  return new Response(`<!doctype html><html lang="${lang}"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>${t.title}</title>
<link rel="icon" href="/favicon.svg">
<style>body{color:#eef1f7;background:#090b10;font:17px/1.5 system-ui;margin:0}main{max-width:480px;margin:12vh auto;padding:24px}
button{background:#8fa8ff;border:0;color:#090b10;font:inherit;font-weight:650;padding:12px 20px;border-radius:12px;cursor:pointer}
button:disabled{opacity:.5;cursor:default}a{color:#8fa8ff}p{color:#c5cbd7}h1{line-height:1.15}#message{min-height:1.5em}</style>
<main><a href="${t.root}"><img src="/favicon.svg" width="48" height="48" alt="Nightglass"></a><h1>${t.title}</h1>
<p><strong>${t.once}</strong></p><p>${t.lede}</p><p>${t.key}</p>
<button id="buy" disabled>${sandbox ? t.test : t.buy}</button>
<p id="message" role="status">${open ? '' : t.closed}</p>
<p><a href="${t.root}license/">${t.lost}</a></p>
<a href="${t.root}terms/">${t.terms}</a> · <a href="${t.root}refunds/">${t.refunds}</a> · <a href="${t.root}privacy/">${t.privacy}</a> · <a href="mailto:support@marcdown.dev">${t.support}</a></main>${open ? script : ''}</html>`, {
    status: open ? 200 : 503,
    headers: { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store', 'X-Robots-Tag': 'noindex' },
  });
}
