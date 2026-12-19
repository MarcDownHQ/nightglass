import { readFileSync, writeFileSync } from 'node:fs';

const report = new URL('../licenses/rust-crates.html', import.meta.url);
const html = readFileSync(report, 'utf8');
writeFileSync(report, html.replace(/[ \t\r]+$/gm, ''));
