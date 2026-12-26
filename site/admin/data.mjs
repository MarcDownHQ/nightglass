import { execFile } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { paddleOrder, paddlePrices } from '../worker/providers.mjs';
import { licenseKey, sha256 } from '../worker/signing.mjs';

const run = promisify(execFile);
const config = async name => JSON.parse(await readFile(join(homedir(), '.local/share/nightglass-release', name), 'utf8'));

export async function query(sql) {
  const { stdout } = await run('./node_modules/.bin/wrangler',
    ['d1', 'execute', 'nightglass-licenses', '--remote', '--json', '--command', sql],
    { cwd: new URL('../', import.meta.url), timeout: 60000, maxBuffer: 8 * 1024 * 1024 });
  const result = JSON.parse(stdout);
  if (!result.length || result.some(row => !row.success)) throw Error('D1 query failed');
  return result.at(-1).results;
}

export async function issue(label, retrieve, secret, execute = query) {
  if (typeof label !== 'string' || !/^[a-z0-9_-]{1,48}$/.test(label)) return null;
  if (typeof secret !== 'string' || secret.length < 32) throw Error('Missing licence secret');
  const key = await licenseKey(secret, 'gift', label);
  const digest = await sha256(key);
  const [row] = await execute(retrieve
    ? `SELECT digest FROM licenses WHERE provider='gift' AND reference='${label}' AND revoked=0`
    : `INSERT INTO licenses (digest,provider,reference,created)
    VALUES ('${digest}','gift','${label}',unixepoch())
    ON CONFLICT(provider,reference) DO NOTHING RETURNING digest`);
  return row?.digest === digest ? key : null;
}

export async function gift(label, retrieve) {
  return issue(label, retrieve, (await config('license-live.json')).LICENSE_SECRET);
}

async function pages(key, path, send) {
  const rows = [];
  let url = new URL(path, 'https://api.paddle.com/');
  const seen = new Set();
  while (url) {
    if (url.origin !== 'https://api.paddle.com' || seen.has(url.href)) throw Error('Invalid pagination');
    seen.add(url.href);
    const response = await send(url, {
      headers: { Authorization: 'Bearer ' + key, 'Paddle-Version': '1' },
      redirect: 'error', signal: AbortSignal.timeout(15000),
    });
    if (!response.ok) throw Error('Paddle unavailable');
    const { data, meta } = await response.json();
    rows.push(...data);
    url = meta.pagination.has_more ? new URL(meta.pagination.next) : null;
  }
  return rows;
}

function amount(value) {
  if (typeof value !== 'string' || !/^-?\d+$/.test(value) || !Number.isSafeInteger(Number(value))) {
    throw Error('Missing or invalid amount');
  }
  return Number(value);
}

export async function sales(key, prices, send = fetch) {
  const [transactions, adjustments] = await Promise.all([
    pages(key, 'transactions?status=completed&per_page=30', send),
    pages(key, 'adjustments?status=approved&action=refund,credit,chargeback&per_page=50', send),
  ]);
  const orders = new Map();
  for (const tx of transactions) {
    if (!paddleOrder(tx, prices)) continue;
    const { totals, adjusted_totals: net } = tx.details;
    orders.set(tx.id, {
      id: tx.id, currency: tx.currency_code, gross: amount(totals.total),
      earned: net.earnings === null ? null : amount(net.earnings),
      refunded: 0, credits: 0, chargebacks: 0,
    });
  }
  for (const a of adjustments) {
    const order = orders.get(a.transaction_id);
    if (!order || a.status !== 'approved') continue;
    const field = { refund: 'refunded', credit: 'credits', chargeback: 'chargebacks' }[a.action];
    order[field] += amount(a.totals.total);
  }
  return [...orders.values()];
}

async function paddle() {
  const { site_key } = await config('paddle-live.json');
  const { vars } = JSON.parse(await readFile(new URL('../wrangler.jsonc', import.meta.url), 'utf8'));
  return sales(site_key, paddlePrices(vars));
}

async function licenses(execute) {
  const all = [];
  let after = 0;
  for (;;) {
    const rows = await execute(`SELECT rowid, provider, created, checked, revoked, sent,
      CASE WHEN provider IN ('gift','paddle') THEN reference ELSE substr(digest,1,16) END AS id
      FROM licenses WHERE rowid > ${after} ORDER BY rowid LIMIT 1000`);
    all.push(...rows);
    if (rows.length < 1000) return all.reverse();
    after = rows.at(-1).rowid;
  }
}

export async function snapshot(execute = query, loadSales = paddle) {
  const at = Math.floor(Date.now() / 1000);
  const [rows, trials, orders] = await Promise.all([
    licenses(execute),
    execute(`SELECT date(started,'unixepoch') AS day, count(*) AS started,
      sum(unlocked IS NULL) AS unknown, sum(unlocked IS 1) AS unlocked,
      sum(unlocked IS 0 AND started + 604800 > ${at}) AS running,
      sum(unlocked IS 0 AND started + 604800 <= ${at}) AS expired
      FROM trials GROUP BY day ORDER BY day DESC`),
    loadSales().catch(() => null),
  ]);
  return { at, licenses: rows, trials, orders };
}
