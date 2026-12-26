<script lang="ts">
  import Support from './lib/Support.svelte';
  import About from './lib/About.svelte';
  import { panels } from './lib/dialogs.svelte';
  import Unlock from './lib/Unlock.svelte';
  import { playback } from './lib/access.svelte';
  import NearbyDialog from './lib/NearbyDialog.svelte';
  import { nearby } from './lib/nearby.svelte';
  import { emitTo, listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { runAutomation } from './lib/automation';
  import { device } from './lib/device.svelte';
  import { startGamepad } from './lib/gamepad';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { MOBILE, IOS } from './lib/platform';
  import { ANDROID, t } from './lib/i18n.svelte';
  import ChannelNumberDialog from './lib/ChannelNumberDialog.svelte';
  import JoinDialog from './lib/JoinDialog.svelte';
  import { library } from './lib/library.svelte';
  import { nav } from './lib/nav.svelte';
  import { prefs } from './lib/prefs';
  import { options } from './lib/options.svelte';
  import { player } from './lib/player.svelte';
  import PlayPromptDialog from './lib/PlayPromptDialog.svelte';
  import PromptDialog from './lib/PromptDialog.svelte';
  import ReminderBanner from './lib/ReminderBanner.svelte';
  import { store } from './lib/store.svelte';
  import SyncCard from './lib/SyncCard.svelte';
  import { displayName } from './lib/theme';
  import { multiview } from './lib/tilesState.svelte';
  import { updater } from './lib/updater.svelte';
  import { backdropClip, hole } from './lib/video.svelte';
  import WidevineDialog from './lib/WidevineDialog.svelte';
  import { widevine } from './lib/widevine.svelte';

  let W = $state(innerWidth);
  let H = $state(innerHeight);
  let ready = $state(false);

  /** Each interface is loaded when it is the one shown: a phone never reads the television's screens. */
  const SHELLS = {
    desktop: () => import('./lib/DesktopShell.svelte'),
    phone: () => import('./phone/PhoneShell.svelte'),
    tv: () => import('./tv/TvShell.svelte'),
  };

  function cancelExit() {
    device.cancelExit();
  }

  function cancelOnOtherKey(e: KeyboardEvent) {
    if (!['Escape', 'GoBack', 'BrowserBack'].includes(e.key)) cancelExit();
  }

  /** The mini player's window shows what plays; it asks once it opens. */
  function sendPip() {
    if (player.pip) void emitTo('pip', 'pip-info', { title: displayName(player.current?.title ?? ''), paused: player.paused });
  }
  $effect(sendPip);

  onMount(async () => {
    void playback.init();
    void listen('pip-ready', sendPip);
    void updater.check('launch');
    if (!MOBILE && options.startFullscreen) void getCurrentWindow().setFullscreen(true);
    if (!IOS) void widevine.load();
    startGamepad();
    // A channel moved away from this device must not start again on the next launch.
    const start = options.startScreen === 'last' && prefs.get('movedAway') === '1' ? 'home' : options.startScreen;
    nav.section = start === 'home' ? 'home' : 'live';
    await store.init();
    ready = true;
    void nearby.init();
    if (start === 'last' && library.recents[0]) nav.focusChannel = library.recents[0];
    await runAutomation();
  });
</script>

<svelte:window bind:innerWidth={W} bind:innerHeight={H} onblur={cancelExit} onpointerdowncapture={cancelExit} onkeydowncapture={cancelOnOtherKey} />
<svelte:document onvisibilitychange={cancelExit} />

<div
  class="backdrop"
  style:clip-path={multiview.open
    ? backdropClip(W, H, ...multiview.rects.map((r, i) => (multiview.playing(i) ? r : null)))
    : backdropClip(W, H, hole.rect)}
></div>

{#await SHELLS[device.form]() then { default: Shell }}
  <Shell {ready} />
{:catch}
  <section class="failed" role="alert">
    <p>{t('The interface could not load.')}</p>
    <button onclick={() => { device.set('auto'); location.reload(); }}>{t('Retry')}</button>
  </section>
{/await}

{#if panels.support}<Support />{/if}
{#if panels.about}<About />{/if}
<ChannelNumberDialog />
<ReminderBanner />
<SyncCard />
<JoinDialog />
<PromptDialog />
{#if !ANDROID}<WidevineDialog />{/if}
<PlayPromptDialog />
<NearbyDialog />
{#if !device.playStore}<Unlock />{/if}

{#if device.exitPending || player.osd}
  <div class="toast" role="status">{device.exitPending ? t('Press Back again to exit') : player.osd}</div>
{/if}

<style>
  .failed {
    position: fixed;
    inset: 0;
    display: grid;
    place-content: center;
    text-align: center;
  }
  .failed button {
    background: var(--raised);
    border-radius: 12px;
    padding: 14px;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    background: var(--bg);
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: calc(40px + var(--inset-bottom));
    z-index: 90;
    width: max-content;
    max-width: calc(100vw - 32px);
    transform: translateX(-50%);
    padding: 9px 18px;
    border-radius: 999px;
    background: rgb(10 12 17 / 0.9);
    border: 1px solid var(--border-strong);
    font-size: 15px;
    font-weight: 600;
    pointer-events: none;
  }
</style>
