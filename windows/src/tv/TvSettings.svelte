<script lang="ts">
  import { playback } from '../lib/access.svelte';
  import type { Access } from './access';
  import { panels } from '../lib/dialogs.svelte';
  import PrivacyLink from '../lib/PrivacyLink.svelte';
  import { onlineSubs } from '../lib/onlineSubtitles.svelte';
  import { player } from '../lib/player.svelte';
  import { ratings } from '../lib/ratings.svelte';
  import { nearby } from '../lib/nearby.svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { device, type FormChoice } from '../lib/device.svelte';
  import { fades } from '../lib/fades';
  import { ANDROID, i18n, t, type Language } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import type { SortMode } from '../lib/lineup';
  import { options, type StartScreen } from '../lib/options.svelte';
  import { sync } from '../lib/sync.svelte';
  import { updater } from '../lib/updater.svelte';
  import { widevine } from '../lib/widevine.svelte';

  let { access, trial }: { access?: Access; trial: string } = $props();
  const play = $derived(
    access?.access === 'owned' ? t('Playback unlocked') :
    access?.status === 'pending' ? [trial, t('Payment pending. Playback unlocks once Google Play confirms it.')].filter(Boolean).join(' · ') :
    access?.access === 'expired' ? t('Your 7-day trial has ended') :
    access?.access === 'available' ? t('7-day trial available') :
    trial || t('Checking Google Play…')
  );

  /** Settings with a remote: each line shows its choice, OK moves to the next one. */
  let version = $state('');
  $effect(() => void getVersion().then((v) => (version = v)));

  const FORMS: Record<FormChoice, string> = { auto: 'Automatic', desktop: 'Computer', phone: 'Phone', tv: 'Television' };
  const STARTS: Record<StartScreen, string> = { home: 'Home', live: 'Live', last: 'Last channel' };
  const RELOADS: Record<number, string> = { 6: 'every 6 hours', 12: 'every 12 hours', 24: 'every day', 0: 'only at launch' };
  const LANGUAGES: Record<Language, string> = { auto: 'Same as the device', en: 'English', fr: 'Français' };
  const SORTS: Record<SortMode, string> = { playlist: 'Playlist order', name: 'Name', number: 'Number', watched: 'Most watched' };

  function after<T>(list: T[], value: T): T {
    return list[(list.indexOf(value) + 1) % list.length];
  }

  function setLibrary<K extends 'sort' | 'mergeDuplicates'>(key: K, value: (typeof library)[K]) {
    library[key] = value;
    library.persist(key);
  }

  function protect() {
    if (widevine.enabled) void widevine.remove();
    else widevine.explain();
  }
</script>

<section class="settings">
  <h1 class="tv-screen-title display">{t('Settings')}</h1>
  <div class="list" data-focus-group use:fades>
    {#snippet line(label: string, hint: string, value: string, act: () => void, first = false, busy = false)}
      <button class="tv-row line" aria-disabled={busy} data-focus-default={first ? '' : undefined} onclick={act}>
        <span class="text"><b>{label}</b><small>{hint}</small></span>
        {#if value}<span class="value">{value}</span>{:else}<span aria-hidden="true" class="icon go">&#xE76C;</span>{/if}
      </button>
    {/snippet}

    {#if playback.state && !device.playStore}
      {@render line(t('Playback access'), playback.label, '', () => { playback.open = true; })}
    {/if}
    {#if playback.state && device.playStore}
      {@render line(t('Playback access'), play, '', () => window.dispatchEvent(new Event('ng-access-prompt')))}
    {/if}
    {#if device.forms.length > 1}
      {@render line(
        t('Interface'),
        t('Automatic picks from the device: a television, a phone or a computer.'),
        t(FORMS[device.choice]),
        () => device.set(after<FormChoice>(['auto', ...device.forms], device.choice)),
        true,
      )}
    {/if}
    {@render line(t('At launch'), t('The screen the app opens on.'), t(STARTS[options.startScreen]), () =>
      options.set('startScreen', after<StartScreen>(['home', 'live', 'last'], options.startScreen)),
    )}
    {#if !sync.status}
      {@render line(t('Watch together'), t('Code given by the host'), t('Join'), () => (sync.joinOpen = true))}
    {:else}
      {@render line(t('Watch together'), sync.status.code ?? '', sync.hosting ? t('Stop') : t('Leave'), () => sync.stop())}
    {/if}
    {@render line(t('Nearby devices'), t('Pair on your home network to share what is playing and move it between screens.'), '', () => nearby.open('devices'))}
    {@render line(t('Language'), '', i18n.choice === 'auto' ? t(LANGUAGES.auto) : LANGUAGES[i18n.choice], () => i18n.set(after<Language>(['auto', 'en', 'fr'], i18n.choice)))}
    {@render line(t('Reload catalogs and guides'), '', t(RELOADS[options.refreshHours] ?? RELOADS[12]), () => options.set('refreshHours', after([6, 12, 24, 0], options.refreshHours)))}
    {@render line(t('IMDb ratings'), t('Send movie and series titles or IMDb IDs to Cinemeta to look up ratings.'), ratings.enabled ? t('Turned on') : t('Turned off'), () => ratings.toggle())}
    {@render line(t('Online subtitles'), t('Send titles to Cinemeta and IMDb IDs and episode numbers to OpenSubtitles via Stremio.'), onlineSubs.enabled ? t('Turned on') : t('Turned off'), () => onlineSubs.toggle(player.current?.media))}
    {@render line(t('Channel order'), '', t(SORTS[library.sort]), () => setLibrary('sort', after<SortMode>(['playlist', 'name', 'number', 'watched'], library.sort)))}
    {@render line(t('Merge HD, SD and backup feeds'), t('One line per channel, its feeds behind it.'), library.mergeDuplicates ? t('Turned on') : t('Turned off'), () =>
      setLibrary('mergeDuplicates', !library.mergeDuplicates),
    )}
    {#if !ANDROID}
    {@render line(
      t('Protected content (Widevine)'),
      widevine.version ? t('Google’s Widevine module {version} is installed', { version: widevine.version }) : t('Off: they are grayed out. Turning it on downloads a module from Google.'),
      widevine.enabled ? t('Turned on') : t('Turned off'),
      protect,
    )}
    {:else}
      <PrivacyLink />
    {/if}
    {#if updater.canCheck}
      <button class="tv-row line" aria-disabled={updater.busy} onclick={() => updater.check()}>
        <span class="text"><b>{t('Check for updates')}</b><small role="status">{updater.status}</small></span>
        <span class="value icon" aria-hidden="true">&#xE72C;</span>
      </button>
    {/if}
    {#if updater.available}
      {@render line(
        t('Install {version}', { version: updater.available.version }),
        updater.error ?? '',
        updater.progress === null ? '' : t('Updating {percent}%', { percent: Math.round(updater.progress * 100) }),
        () => updater.install(),
        false,
        updater.busy,
      )}
    {/if}
    {@render line(t('Contact support'), '', '', () => (panels.support = true))}
    {@render line(t('About Nightglass'), '', '', () => (panels.about = true))}
  </div>
  <p class="tv-hint">Nightglass {version}</p>
</section>

<style>
  .settings {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: var(--safe-y) var(--safe-x) 0 4px;
    max-width: 700px;
  }
  h1 {
    padding: 2px 14px 0;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 60px 0;
  }
  .line {
    min-height: 58px;
    padding: 8px 16px;
    gap: 20px;
  }
  .line[aria-disabled='true']:not(:focus) {
    opacity: 0.6;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .text b {
    font-size: 16px;
    font-weight: 600;
  }
  .text small {
    font-size: 12.5px;
    line-height: 1.35;
    color: var(--muted);
  }
  .text small:empty {
    display: none;
  }
  .go {
    flex: none;
    font-size: 13px;
    color: var(--muted);
  }
  .value {
    flex: none;
    font-size: 15px;
    font-weight: 600;
    color: var(--accent);
  }
  .tv-hint {
    padding: 0 16px 16px;
  }
</style>
