import { REPO } from '../copy';
import { lang } from '../tv/screen';
import { $, $$ } from './ui';

const suffixes: Record<string, string> = {
  exe: '-setup.exe',
  dmg: '.dmg',
  appimage: '.AppImage',
  deb: '.deb',
  rpm: '.rpm',
  arch: '.pkg.tar.zst',
  armv7: '-armv7.apk',
  aarch64: '-aarch64.apk',
};

type Asset = { name: string; size: number };
type Release = { tag_name: string; published_at: string; assets: Asset[]; draft: boolean; prerelease: boolean };

function platform(agent: string) {
  // iPadOS can request desktop pages with a Macintosh user agent.
  if (/iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 0)) return;
  if (/Android/.test(agent)) return 'android';
  if (/Windows/.test(agent)) return 'windows';
  if (/Mac OS/.test(agent)) return 'macos';
  if (/Linux/.test(agent)) return 'linux';
}

function render(release?: Release) {
  if (release) {
    const version = release.tag_name.slice(1);
    const date = new Date(release.published_at).toLocaleDateString(lang === 'fr' ? 'fr-FR' : 'en-GB', {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
      timeZone: 'UTC',
    });
    const details = $('[data-release]');
    details.textContent = details.dataset.release!.replace('{version}', version).replace('{date}', date) + ' ';
    $('[data-version]').textContent = `Version ${version}. `;
    const base = `${REPO}/releases/download/${release.tag_name}`;
    for (const link of $$<HTMLAnchorElement>('.get-notes a')) link.href = `${base}/${link.textContent}`;
    for (const group of $$('.files')) {
      for (const link of $$<HTMLAnchorElement>('[data-asset]', group)) {
        const asset = release.assets.find((a) => a.name.endsWith(suffixes[link.dataset.asset!]));
        if (!asset) continue;
        link.href = `${base}/${encodeURIComponent(asset.name)}`;
        $('.size', link).textContent = `${Math.round(asset.size / 1048576)} ${lang === 'fr' ? 'Mo' : 'MB'}`;
        link.hidden = false;
        $('[data-latest]', group).hidden = true;
      }
    }
  }

  const os = platform(navigator.userAgent);
  if (!os) return;
  const row = $(`tr[data-os="${os}"]`);
  row.classList.add('current');
  if (os === 'android' && row.previousElementSibling) row.parentElement!.prepend(row);
  const download = $<HTMLAnchorElement>('[data-download]');
  download.textContent = download.dataset.download!.replace('{os}', $('th', row).textContent!);
  const files = $$<HTMLAnchorElement>('[data-asset]:not([hidden])', row);
  if (files.length === 1 && (os === 'windows' || os === 'macos')) download.href = files[0].href;
}

async function latest(): Promise<Release | undefined> {
  const response = await fetch('https://api.github.com/repos/MarcDownHQ/nightglass/releases/latest', {
    credentials: 'omit',
    referrerPolicy: 'no-referrer',
    signal: AbortSignal.timeout(6000),
  });
  if (!response.ok) return;
  const data: Release = await response.json();
  if (
    !data.draft &&
    !data.prerelease &&
    /^v\d+\.\d+\.\d+$/.test(data.tag_name) &&
    Number.isFinite(Date.parse(data.published_at)) &&
    Array.isArray(data.assets) &&
    data.assets.every((a) => typeof a.name === 'string' && Number.isFinite(a.size) && a.size > 0)
  ) {
    return data;
  }
}

// Keep GitHub's permanent latest-release links on network errors or rate limits.
let release: Release | undefined;
render();
document.addEventListener('localechange', () => render(release));
latest()
  .catch(() => undefined)
  .then((data) => {
    release = data;
    if (data) render(data);
  });
