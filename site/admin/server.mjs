import { randomBytes } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { gift, snapshot } from './data.mjs';

const assets = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/app.js', ['app.js', 'text/javascript']],
  ['/style.css', ['style.css', 'text/css']],
  ['/icon.svg', ['../public/favicon.svg', 'image/svg+xml']],
  ['/sans.woff2', ['../../windows/src/assets/ng-sans.woff2', 'font/woff2']],
]);

export async function start(read = snapshot, create = gift) {
  const token = randomBytes(32).toString('hex');
  const server = createServer(async (req, res) => {
    res.setHeader('Cache-Control', 'no-store');
    res.setHeader('Content-Security-Policy', "default-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; object-src 'none'");
    res.setHeader('Referrer-Policy', 'same-origin');
    res.setHeader('X-Content-Type-Options', 'nosniff');
    const reject = code => res.writeHead(code).end();
    if (req.headers.host !== host) return reject(403);
    try {
      if (req.method === 'GET' && assets.has(req.url)) {
        const [file, type] = assets.get(req.url);
        res.setHeader('Content-Type', type);
        return res.end(await readFile(new URL(file, import.meta.url)));
      }
      if (req.method !== 'POST' || req.headers.origin !== 'http://' + host ||
          req.headers.authorization !== 'Bearer ' + token) return reject(403);
      res.setHeader('Content-Type', 'application/json');
      if (req.url === '/snapshot') return res.end(JSON.stringify(await read()));
      if (req.url !== '/gift' && req.url !== '/retrieve') return reject(404);
      let label = '';
      for await (const chunk of req) {
        label += chunk;
        if (label.length > 48) return reject(400);
      }
      const key = await create(label, req.url === '/retrieve');
      if (!key) return reject(409);
      res.end(JSON.stringify({ key }));
    } catch {
      reject(503);
    }
  });
  await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
  const host = '127.0.0.1:' + server.address().port;
  return { server, url: 'http://' + host + '/#' + token };
}

if (import.meta.main) {
  const { url } = await start();
  console.log('Nightglass · Live licenses. Keep this link private. Ctrl+C stops the dashboard.\n' + url);
  if (process.stdout.isTTY && !process.argv.includes('--no-open')) {
    const open = process.platform === 'darwin' ? 'open' : 'xdg-open';
    spawn(open, [url], { stdio: 'ignore' }).on('error', () => console.log('Open the link above in your browser.'));
  }
}
