import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const report = new URL('../licenses/rust-crates.html', import.meta.url);
const html = readFileSync(report, 'utf8');
const { packages } = JSON.parse(execFileSync('cargo', [
  'metadata', '--locked', '--format-version', '1', '--manifest-path', 'src-tauri/Cargo.toml',
], { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 }));

const notices = [];
for (const crate of packages) {
  const label = crate.name + ' ' + crate.version;
  if (!html.includes('>' + label + '</a>')) continue;
  if (!['aws-lc-rs', 'aws-lc-sys', 'curve25519-dalek', 'sha1_smol'].includes(crate.name)) continue;
  const files = crate.name === 'sha1_smol' ? ['LICENSE', 'AUTHORS'] : ['LICENSE'];
  const text = files.map(file => readFileSync(join(dirname(crate.manifest_path), file), 'utf8')).join('\n');
  const escaped = text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
  notices.push('<h3>' + label + '</h3>\n<pre>' + escaped + '</pre>');
}

const appendix = ['<h2>Upstream copyright notices</h2>', ...notices.sort(), '</body>'].join('\n');
writeFileSync(report, html.replace('</body>', () => appendix).replace(/[ \t\r]+$/gm, ''));
