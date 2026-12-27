<script lang="ts">
  import { playback } from './access.svelte';
  import { onlineSubs } from './onlineSubtitles.svelte';
  import { player } from './player.svelte';
  import { ratings } from './ratings.svelte';
  import { nearby } from './nearby.svelte';
  import { i18n, t, type Language } from './i18n.svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { device, type FormChoice } from './device.svelte';
  import { organizer, panels } from './dialogs.svelte';
  import { errorText } from './errors';
  import Modal from './Modal.svelte';
  import { options, type StartScreen } from './options.svelte';
  import { exportSettings, importSettings } from './settings';
  import { multiview } from './tilesState.svelte';
  import { updater } from './updater.svelte';
  import { widevine } from './widevine.svelte';

  let version = $state('');
  $effect(() => void getVersion().then((v) => (version = v)));

  const STARTS: [StartScreen, string, string][] = [
    ['home', 'Home', 'The last channel, recents, favorites and what was left half-watched'],
    ['live', 'Live', 'The channel list'],
    ['last', 'Last channel', 'Live, playing the channel watched last'],
  ];
  const FORMS: Record<FormChoice, string> = { auto: 'Automatic', desktop: 'Computer', phone: 'Phone', tv: 'Television' };

  let switching = $state(false);
  let switchError = $state('');

  async function setInterface(select: HTMLSelectElement) {
    const choice = select.value as FormChoice;
    switching = true;
    switchError = '';
    try {
      if (choice === 'tv' && multiview.open) await multiview.close('replace');
      device.set(choice);
    } catch (e) {
      select.value = device.choice;
      switchError = errorText(e);
    } finally {
      switching = false;
    }
  }
</script>

{#snippet go(title: string, hint: string, open: () => void)}
  <button class="go" onclick={open}>
    <span><b>{title}</b><small>{hint}</small></span>
    <span aria-hidden="true" class="icon">&#xE76C;</span>
  </button>
{/snippet}

<Modal title={t('Settings')} close={() => (panels.settings = false)}>
  <div class="settings">
    {#if playback.state}
      {@render go(t('Playback access'), playback.label, () => (playback.open = true))}
    {/if}
    {@render go(t('Nearby devices'), t('Pair on your home network to share what is playing and move it between screens.'), () => {
      panels.settings = false;
      nearby.open('devices');
    })}
    <section>
      <h3>{t('At launch')}</h3>
      {#each STARTS as [value, label, hint] (value)}
        <label class="choice">
          <input type="radio" name="start" checked={options.startScreen === value} onchange={() => options.set('startScreen', value)} />
          <span><b>{t(label)}</b><small>{t(hint)}</small></span>
        </label>
      {/each}
      <label class="choice">
        <input type="checkbox" checked={options.startFullscreen} onchange={(e) => options.set('startFullscreen', e.currentTarget.checked)} />
        <span><b>{t('Fullscreen window')}</b><small>{t('F11 switches at any time')}</small></span>
      </label>
    </section>

    <section>
      <h3>{t('Sources')}</h3>
      <label class="choice">
        <input type="checkbox" checked={ratings.enabled} onchange={() => ratings.toggle()} />
        <span><b>{t('IMDb ratings')}</b><small>{t('Send movie and series titles or IMDb IDs to Cinemeta to look up ratings.')}</small></span>
      </label>
      <label class="choice">
        <input type="checkbox" checked={onlineSubs.enabled} onchange={() => onlineSubs.toggle(player.current?.media)} />
        <span><b>{t('Online subtitles')}</b><small>{t('Send titles to Cinemeta and IMDb IDs and episode numbers to OpenSubtitles via Stremio.')}</small></span>
      </label>
      <label class="select">
        {t('Reload catalogs and guides')}
        <select value={options.refreshHours} onchange={(e) => options.set('refreshHours', Number(e.currentTarget.value))}>
          <option value={6}>{t('every 6 hours')}</option>
          <option value={12}>{t('every 12 hours')}</option>
          <option value={24}>{t('every day')}</option>
          <option value={0}>{t('only at launch')}</option>
        </select>
      </label>
    </section>

    <section>
      <h3>{t('Protected content (Widevine)')}</h3>
      <label class="choice">
        <input
          type="checkbox"
          checked={widevine.enabled}
          onchange={(e) => {
            const on = e.currentTarget.checked;
            e.currentTarget.checked = widevine.enabled;
            if (on) {
              panels.settings = false;
              widevine.explain();
            } else void widevine.remove();
          }}
        />
        <span
          ><b>{t('Play protected channels, movies and episodes')}</b><small
            >{widevine.version ? t('Google’s Widevine module {version} is installed', { version: widevine.version }) : t('Off: they are grayed out. Turning it on downloads a module from Google.')}</small
          ></span
        >
      </label>
    </section>

    <section>
      <h3>{t('Watch together')}</h3>
      <label class="choice">
        <input type="checkbox" checked={options.restream} onchange={(e) => options.set('restream', e.currentTarget.checked)} />
        <span
          ><b>{t('Pass on what you share to viewers who cannot open it')}</b><small
            >{t('Live channels then play through Nightglass, which sends them to those viewers from your connection. Never protected channels.')}</small
          ><small class="warn"
            >{t('Sharing an IPTV subscription with people who do not have one may break your provider’s terms.')}</small
          ></span
        >
      </label>
    </section>

    <section>
      <h3>{t('Language')}</h3>
      <label class="select">
        <select value={i18n.choice} onchange={(e) => i18n.set(e.currentTarget.value as Language)}>
          <option value="auto">{t('Same as the device')}</option>
          <option value="en">English</option>
          <option value="fr">Français</option>
        </select>
      </label>
    </section>

    <section>
      <h3>{t('Interface')}</h3>
      <label class="select">
        <select value={device.choice} disabled={switching} onchange={(e) => setInterface(e.currentTarget)}>
          {#each ['auto', ...device.forms] as const as f (f)}
            <option value={f}>{t(FORMS[f])}</option>
          {/each}
        </select>
      </label>
      {#if switchError}<small role="alert">{switchError}</small>{/if}
      <small class="hint">{t('Television is drawn for a remote control or a gamepad, from the couch.')}</small>
    </section>

    <section>
      <h3>{t('Interface size')}</h3>
      <div class="zoom">
        <button onclick={() => options.stepZoom(-0.1)} aria-label={t('Smaller (Ctrl −)')} title={t('Smaller (Ctrl −)')} class="icon">&#xE738;</button>
        <span class="mono">{t('{n}%', { n: Math.round(options.zoom * 100) })}</span>
        <button onclick={() => options.stepZoom(0.1)} aria-label={t('Larger (Ctrl +)')} title={t('Larger (Ctrl +)')} class="icon">&#xE710;</button>
        <button class="link" disabled={options.zoom === 1} onclick={() => options.set('zoom', 1)}>{t('Reset (Ctrl 0)')}</button>
      </div>
      <small class="hint">{t('Larger for a TV across the room.')}</small>
    </section>

    {@render go(t('Channels and parental control'), t('Categories, favorites lists and PIN…'), () => {
      panels.settings = false;
      organizer.open = true;
    })}

    <section>
      <h3>{t('Settings file')}</h3>
      <div class="row">
        <button class="link" onclick={exportSettings}>{t('Export…')}</button>
        <button class="link" onclick={importSettings}>{t('Import…')}</button>
      </div>
      <small class="hint">{t('Back up sources, plugins, favorites, lists, hidden categories and progress.')}</small>
    </section>

    <section>
      <h3>Nightglass {version}</h3>
      <div class="row">
        <button
          class="link"
          onclick={() => {
            panels.settings = false;
            panels.help = true;
          }}>{t('Keyboard shortcuts (?)')}</button
        >
        {#if updater.canCheck}
          <button class="link" disabled={updater.busy} onclick={() => updater.check()}>{t('Check for updates')}</button>
        {/if}
        {#if updater.available}
          <button class="link" disabled={updater.busy} onclick={() => updater.install()}>
            {updater.progress === null ? t('Install {version}', { version: updater.available.version }) : t('Updating {percent}%', { percent: Math.round(updater.progress * 100) })}
          </button>
        {/if}
      </div>
      {#if updater.canCheck}<small class="hint" role="status">{updater.error ?? updater.status}</small>{/if}
      <button class="link" onclick={() => (panels.support = true)}>{t('Contact support')}</button>
      <button class="link" onclick={() => (panels.about = true)}>{t('About Nightglass')}</button>
    </section>
  </div>
</Modal>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 26px;
  }
  .go {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    border-radius: var(--r-m);
    background: var(--surface);
    text-align: left;
  }
  .go:hover {
    background: var(--raised);
  }
  .go > span:first-child {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .go b {
    font-size: 15px;
    font-weight: 600;
  }
  .go small {
    font-size: 13px;
    color: var(--muted);
  }
  .go .icon {
    font-size: 12px;
    color: var(--muted);
  }
  .go + .go {
    margin-top: -14px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0 0 2px;
    font-size: 16px;
    font-weight: 650;
  }
  .choice {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    cursor: pointer;
  }
  /* Radios and the checkbox share one box, centred on the first line of the label. */
  .choice input {
    flex: none;
    margin: 1px 0 0;
  }
  .choice span {
    display: flex;
    flex-direction: column;
  }
  .choice b {
    font-size: 15px;
    font-weight: 550;
    line-height: 20px;
  }
  .choice small,
  .hint {
    font-size: 13px;
    color: var(--dim);
  }
  .choice small.warn {
    margin-top: 4px;
    color: var(--fav);
  }
  .select {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 15px;
  }
  .zoom {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .zoom button:not(.link) {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    border: 1px solid rgb(233 236 242 / 0.2);
    font-size: 12px;
  }
  .zoom .link {
    align-self: center;
  }
  .zoom span {
    min-width: 56px;
    text-align: center;
  }
  .row {
    display: flex;
    gap: 20px;
  }
  /* 19 px: an odd line for the capitals, an odd number of pixels tall, to sit in its middle. */
  .link {
    align-self: flex-start;
    color: var(--cyan);
    font-size: 15px;
    line-height: 19px;
  }
  .link:disabled {
    opacity: 0.4;
  }
  .select, .zoom, .row {
    flex-wrap: wrap;
  }
  select {
    max-width: 100%;
  }
</style>
