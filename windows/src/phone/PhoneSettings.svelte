<script lang="ts">
  import { playback } from '../lib/access.svelte';
  import { panels } from '../lib/dialogs.svelte';
  import PrivacyLink from '../lib/PrivacyLink.svelte';
  import { onlineSubs } from '../lib/onlineSubtitles.svelte';
  import { player } from '../lib/player.svelte';
  import { ratings } from '../lib/ratings.svelte';
  import { nearby } from '../lib/nearby.svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { device, type FormChoice } from '../lib/device.svelte';
  import { MOBILE } from '../lib/platform';
  import { i18n, t, type Language } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import type { SortMode } from '../lib/lineup';
  import { options } from '../lib/options.svelte';
  import { updater } from '../lib/updater.svelte';
  import { widevine } from '../lib/widevine.svelte';
  import PhonePage from './PhonePage.svelte';
  import { phone } from './state.svelte';

  /** The choices that hold for the whole app. */
  let version = $state('');
  void getVersion()
    .then((v) => (version = v))
    .catch(() => {});

  const FORMS: Record<FormChoice, string> = { auto: 'Automatic', desktop: 'Computer', phone: 'Phone', tv: 'TV' };
  const forms = $derived<FormChoice[]>(['auto', ...device.forms]);

  const REFRESH: [number, string][] = [
    [6, 'every 6 hours'],
    [12, 'every 12 hours'],
    [24, 'every day'],
    [0, 'only at launch'],
  ];
  const SORTS: [SortMode, string][] = [
    ['playlist', 'Playlist order'],
    ['name', 'Name'],
    ['number', 'Number'],
    ['watched', 'Most watched'],
  ];
  const LANGUAGES: Language[] = ['auto', 'en', 'fr'];
  const languageName = (id: Language) => (id === 'auto' ? t('Same as the device') : id === 'en' ? 'English' : 'Français');

  function refresh() {
    phone.sheet = {
      title: t('Reload catalogs and guides'),
      entries: REFRESH.map(([hours, label]) => ({ label: t(label), checked: options.refreshHours === hours, action: () => options.set('refreshHours', hours) })),
    };
  }

  function keep<K extends 'sort' | 'mergeDuplicates'>(key: K, value: (typeof library)[K]) {
    library[key] = value;
    library.persist(key);
  }

  function order() {
    phone.sheet = {
      title: t('Order'),
      entries: SORTS.map(([mode, label]) => ({ label: t(label), checked: library.sort === mode, action: () => keep('sort', mode) })),
    };
  }

  function language() {
    phone.sheet = {
      title: t('Language'),
      entries: LANGUAGES.map((id) => ({ label: languageName(id), checked: i18n.choice === id, action: () => i18n.set(id) })),
    };
  }

  function protect(e: Event & { currentTarget: HTMLInputElement }) {
    const on = e.currentTarget.checked;
    e.currentTarget.checked = widevine.enabled;
    if (on) widevine.explain();
    else void widevine.remove();
  }
</script>

<PhonePage title={t('Settings')}>
  <section>
    {#if playback.state && !device.playStore}
      <button class="ph-setting ph-row" onclick={() => { playback.open = true; }}>
        <span><b>{t('Playback access')}</b><small>{playback.label}</small></span>
        <span aria-hidden="true" class="icon">&#xE76C;</span>
      </button>
    {/if}
    <button class="ph-setting ph-row" onclick={() => nearby.open('devices')}>
      <span><b>{t('Nearby devices')}</b><small>{t('Pair on your home network to share what is playing and move it between screens.')}</small></span>
      <span aria-hidden="true" class="icon">&#xE76C;</span>
    </button>
  </section>
  {#if device.forms.length > 1}
  <section>
    <h2>{t('Interface')}</h2>
    <div class="segments" role="radiogroup" aria-label={t('Interface')}>
      {#each forms as f (f)}
        <button role="radio" aria-checked={device.choice === f} class:on={device.choice === f} onclick={() => device.set(f)}>{t(FORMS[f])}</button>
      {/each}
    </div>
    <p class="hint">{t('Automatic shows the interface made for this device. TV is made for a remote control.')}</p>
  </section>
  {/if}

  <section>
    <h2>{t('At launch')}</h2>
    <label class="ph-setting">
      <span><b>{t('Play the last channel')}</b><small>{t('The app opens on the channel watched last.')}</small></span>
      <input type="checkbox" role="switch" checked={options.startScreen === 'last'} onchange={(e) => options.set('startScreen', e.currentTarget.checked ? 'last' : 'home')} />
    </label>
  </section>

  <section>
    <h2>{t('Channels')}</h2>
    <button class="ph-setting ph-row" onclick={order}>
      <span><b>{t('Order')}</b><small>{t(SORTS.find(([mode]) => mode === library.sort)?.[1] ?? 'Playlist order')}</small></span>
      <span aria-hidden="true" class="icon">&#xE76C;</span>
    </button>
    <label class="ph-setting">
      <span><b>{t('Merge HD, SD and backup feeds')}</b></span>
      <input type="checkbox" role="switch" checked={library.mergeDuplicates} onchange={(e) => keep('mergeDuplicates', e.currentTarget.checked)} />
    </label>
  </section>

  <section>
    <h2>{t('Sources')}</h2>
    <label class="ph-setting">
      <span><b>{t('IMDb ratings')}</b><small>{t('Send movie and series titles or IMDb IDs to Cinemeta to look up ratings.')}</small></span>
      <input type="checkbox" role="switch" checked={ratings.enabled} onchange={() => ratings.toggle()} />
    </label>
    <label class="ph-setting">
      <span><b>{t('Online subtitles')}</b><small>{t('Send titles to Cinemeta and IMDb IDs and episode numbers to OpenSubtitles via Stremio.')}</small></span>
      <input type="checkbox" role="switch" checked={onlineSubs.enabled} onchange={() => onlineSubs.toggle(player.current?.media)} />
    </label>
    <button class="ph-setting ph-row" onclick={refresh}>
      <span><b>{t('Reload catalogs and guides')}</b><small>{t(REFRESH.find(([h]) => h === options.refreshHours)?.[1] ?? 'only at launch')}</small></span>
      <span aria-hidden="true" class="icon">&#xE76C;</span>
    </button>
    <button class="ph-setting ph-row" onclick={() => phone.open({ kind: 'sources' })}>
      <span><b>{t('Manage the sources')}</b></span>
      <span aria-hidden="true" class="icon">&#xE76C;</span>
    </button>
  </section>

  {#if !MOBILE}
  <section>
    <h2>{t('Protected content (Widevine)')}</h2>
    <label class="ph-setting">
      <span>
        <b>{t('Play protected channels, movies and episodes')}</b>
        <small>{widevine.version ? t('Google’s Widevine module {version} is installed', { version: widevine.version }) : t('Off: they are grayed out. Turning it on downloads a module from Google.')}</small>
      </span>
      <input type="checkbox" role="switch" checked={widevine.enabled} onchange={protect} />
    </label>
  </section>
  {/if}

  <section>
    <h2>{t('Language')}</h2>
    <button class="ph-setting ph-row" onclick={language}>
      <span><b>{languageName(i18n.choice)}</b></span>
      <span aria-hidden="true" class="icon">&#xE76C;</span>
    </button>
  </section>

  <section>
    {#if updater.canCheck}
      <button class="ph-setting ph-row" disabled={updater.busy} onclick={() => updater.check()}>
        <span><b>{t('Check for updates')}</b>{#if updater.status}<small role="status">{updater.status}</small>{/if}</span>
        <span class="icon refresh" aria-hidden="true">&#xE72C;</span>
      </button>
    {/if}
    {#if updater.available}
      <button class="ph-setting ph-row" disabled={updater.busy} onclick={() => updater.install()}>
        <span>
          <b>{updater.progress === null ? t('Install {version}', { version: updater.available.version }) : t('Updating {percent}%', { percent: Math.round(updater.progress * 100) })}</b>
          {#if updater.error}<small>{updater.error}</small>{/if}
        </span>
        <span aria-hidden="true" class="icon">&#xE76C;</span>
      </button>
    {/if}
    {#if MOBILE}<PrivacyLink />{/if}
    <button class="ph-setting ph-row" onclick={() => (panels.support = true)}>
      <span><b>{t('Contact support')}</b></span>
      <span class="icon" aria-hidden="true">&#xE76C;</span>
    </button>
    <button class="ph-setting ph-row" onclick={() => (panels.about = true)}>
      <span><b>{t('About Nightglass')}</b></span>
      <span class="icon" aria-hidden="true">&#xE76C;</span>
    </button>
  </section>
  <p class="about mono">Nightglass {version}</p>
</PhonePage>

<style>
  section {
    margin-top: 10px;
    padding-bottom: 10px;
  }
  h2 {
    padding: 12px var(--gutter) 4px;
    font-size: 14px;
    font-weight: 600;
    color: var(--muted);
  }
  .segments {
    display: flex;
    gap: 4px;
    margin: 8px var(--gutter) 0;
    padding: 4px;
    border-radius: var(--r-m);
    background: var(--surface);
  }
  .segments button {
    flex: 1;
    min-height: 44px;
    border-radius: var(--r-s);
    font-size: 15px;
    font-weight: 500;
    color: var(--soft);
    transition:
      background-color 0.15s,
      color 0.15s;
  }
  @media (max-width: 340px) {
    .segments button {
      padding: 0 4px;
      font-size: 14px;
    }
  }
  .segments button:active {
    background: var(--hover);
  }
  .segments button.on {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 650;
  }
  .hint {
    padding: 10px var(--gutter) 0;
    font-size: 13.5px;
    line-height: 1.4;
    color: var(--muted);
  }
  .ph-setting > .refresh {
    font-size: 15px;
  }
  .about {
    padding: 20px var(--gutter) 32px;
    font-size: 13px;
    color: var(--faint);
  }
</style>
