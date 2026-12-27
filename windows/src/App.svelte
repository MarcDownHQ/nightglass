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
  import { playPrompt } from './lib/playPrompt.svelte';
  import PlayPromptDialog from './lib/PlayPromptDialog.svelte';
  import PromptDialog from './lib/PromptDialog.svelte';
  import ReminderBanner from './lib/ReminderBanner.svelte';
  import { store } from './lib/store.svelte';
  import SyncCard from './lib/SyncCard.svelte';
  import { friendly } from './lib/errors';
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

  /** What is slow to open, unless the place it opens in says it: the player, or the preview of Live. */
  const opening = $derived.by(() => {
    const live = device.form === 'desktop' && nav.section === 'live' && !player.pip;
    if (player.expanded || live) return player.loading || player.error || !player.current ? null : playPrompt.waiting;
    return playPrompt.waiting;
  });

  function cancelExit() {
    device.cancelExit();
  }

  function cancelOnOtherKey(e: KeyboardEvent) {
    if (!['Escape', 'GoBack', 'BrowserBack'].includes(e.key)) cancelExit();
  }

  /** The mini player's window shows what plays; it asks once it opens. */
  function sendPip() {
    if (player.pip) void emitTo('pip', 'pip-info', { title: displayName(player.current?.title ?? ''), paused: player.paused, error: player.failed && friendly(player.failed), opening: player.loading || player.error ? player.awaited : null });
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

<svelte:window onblur={cancelExit} onpointerdowncapture={cancelExit} onkeydowncapture={cancelOnOtherKey} />
<svelte:document onvisibilitychange={cancelExit} />

<div
  class="backdrop"
  bind:clientWidth={W}
  bind:clientHeight={H}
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
  <div class="toast" class:over={player.expanded} role="status">{device.exitPending ? t('Press Back again to exit') : player.osd}</div>
{:else if opening}
  <div class="toast opening" class:over={player.expanded} role="status">{t('Loading {name}…', { name: displayName(opening) })}</div>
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
    bottom: calc(40px + var(--inset-bottom) + var(--details-height, 0px) + var(--bar-height, 0px));
    z-index: 90;
    box-sizing: border-box;
    text-align: center;
    text-wrap: balance;
    width: max-content;
    max-width: calc(100vw - 32px);
    transform: translateX(-50%);
    padding: 9px 18px;
    border-radius: 20px;
    background: var(--raised);
    box-shadow: var(--shadow);
    border: 1px solid var(--border-strong);
    font-size: 15px;
    font-weight: 600;
    pointer-events: none;
  }
  /* Clear of what sits at the bottom: the controls of the player, a phone's tabs and mini player. */
  :global(.form-phone) .toast {
    bottom: calc(136px + var(--inset-bottom));
    border-radius: 22px;
    line-height: 1.3;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    :global(.form-phone) .toast {
      bottom: calc(14px + var(--inset-bottom));
    }
    :global(.form-phone:has(.mini)) .toast {
      bottom: calc(80px + var(--inset-bottom));
    }
  }
  :global(:root.form-phone:has(.float)) .toast:not(.over) {
    top: calc(12px + var(--inset-top));
    bottom: auto;
  }
  :global(:root.form-phone:has(.float):has(.banners)) .toast:not(.over) {
    top: 40%;
  }
  .toast.over,
  :global(.form-phone) .toast.over {
    top: calc(76px + var(--inset-top));
    bottom: auto;
  }
  @media (max-height: 420px) {
    :global(.form-desktop) .toast.over {
      top: calc(var(--tools-bottom, 78px) + 6px);
    }
  }
  /* A reminder or the sync card has the top: over the controls instead. */
  :global(:root:has(.banners, .card.over)) .toast.over,
  :global(:root.form-phone:has(.pill.over)) .toast.over {
    top: auto;
    bottom: calc(110px + var(--inset-bottom));
  }
  /* Too narrow for both side by side: the message has the place of the session for a moment. */
  @media (max-width: 679px) and (min-height: 421px) {
    :global(:root.form-desktop:not(:has(.banners))) .toast.over {
      top: calc(var(--tools-bottom, 78px) + 10px);
      bottom: auto;
    }
  }
  @media (orientation: landscape) and (max-height: 560px) {
    :global(:root.form-phone) .toast.over,
    :global(:root.form-phone:has(.banners, .card.over, .pill.over)) .toast.over {
      top: auto;
      bottom: calc(56px + var(--inset-bottom));
    }
  }
  :global(.form-phone:has(section.watch)) .toast.opening:not(.over) {
    display: none;
  }
  :global(.form-tv) .toast.over {
    top: 78px;
  }
  :global(:root.form-tv:has(.card.over)) .toast.over {
    top: 78px;
    bottom: auto;
  }
  :global(.form-tv:has(.panel.right, .card.over, .pill.over)) .toast.over {
    left: calc(50% - 180px);
    max-width: calc(100vw - 424px);
  }
</style>
