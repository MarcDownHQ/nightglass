<script lang="ts">
  import { playback } from '../lib/access.svelte';
  import { onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount, tick, untrack } from 'svelte';
  import { device } from '../lib/device.svelte';
  import { contextMenu } from '../lib/menuState.svelte';
  import { panels } from '../lib/dialogs.svelte';
  import { ANDROID, dateLocale, t } from '../lib/i18n.svelte';
  import { dial, nav, typing } from '../lib/nav.svelte';
  import { options } from '../lib/options.svelte';
  import { playPrompt } from '../lib/playPrompt.svelte';
  import { player } from '../lib/player.svelte';
  import SourcesView from '../lib/SourcesView.svelte';
  import { sync } from '../lib/sync.svelte';
  import { noSource } from '../lib/noSource';
  import { store } from '../lib/store.svelte';
  import { closes, foreignOnTop, goBack } from './back';
  import { focusOn, focusStart, layer, startFocus } from './focus';
  import { tv } from './state.svelte';
  import './tv.css';

  $effect(() => {
    if ((!player.current && !playPrompt.key) || player.current?.transferred) tv.origin = null;
  });
  import TvBrowse from './TvBrowse.svelte';
  import TvGuide from './TvGuide.svelte';
  import TvHome from './TvHome.svelte';
  import TvLive from './TvLive.svelte';
  import TvMenu from './TvMenu.svelte';
  import TvMoviePage from './TvMoviePage.svelte';
  import { type Access, trialEnd } from './access';
  import TvUnlock from './TvUnlock.svelte';
  import TvPlayer from './TvPlayer.svelte';
  import TvRail from './TvRail.svelte';
  import TvSearch from './TvSearch.svelte';
  import TvSeriesPage from './TvSeriesPage.svelte';
  import TvSettings from './TvSettings.svelte';

  /** The interface of a television: read from the sofa, driven with the arrows, OK and Back of a remote. */
  let { ready }: { ready: boolean } = $props();

  let unlocking = $state(false);
  let access = $state<Access>();
  const trial = $derived(access?.access === 'trial' ? t('Your trial ends {date}', { date: trialEnd(access.ends, dateLocale()) }) : '');
  let rail = $state<HTMLElement>();

  /** The drawing is made for 960 px across: a computer's window is zoomed to it. */
  async function fit() {
    if (ANDROID) return;
    try {
      const win = getCurrentWindow();
      const [size, scale] = await Promise.all([win.innerSize(), win.scaleFactor()]);
      await getCurrentWebview().setZoom(Math.max(1, size.width / scale / 960));
    } catch (e) {
      console.warn(`tv zoom: ${e}`);
    }
  }

  /** Back on a screen: to the menu first, then to Home, then out of the app. */
  function leave(): boolean {
    if (nav.section === 'home' && !panels.settings) return false;
    if (!rail?.contains(document.activeElement) && focusOn(rail?.querySelector<HTMLElement>('[aria-current=page]'))) return true;
    panels.settings = false;
    nav.section = 'home';
    void tick().then(() => focusOn(rail?.querySelector<HTMLElement>('[aria-current=page]')));
    return true;
  }

  /** Into the screen shown, once it has laid out what it measures before drawing (a wall of posters). */
  async function enter() {
    await tick();
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    focusStart();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    if (e.key === 'F11' && !ANDROID) {
      e.preventDefault();
      const win = getCurrentWindow();
      void win.isFullscreen().then((on) => win.setFullscreen(!on));
      return;
    }
    if (e.key === 'Escape' || e.key === 'GoBack' || e.key === 'BrowserBack') {
      if (foreignOnTop()) return;
      e.preventDefault();
      if (!e.repeat && !device.back()) {
        const exit = ANDROID ? invoke('android_exit') : getCurrentWindow().close();
        void exit.catch(() => player.notify(t('Could not close Nightglass. Try again.')));
      }
    } else if (unlocking) return;
    else if (e.key === 'MediaPlayPause' && player.current) player.togglePause();
    else if (e.key === 'MediaStop' && player.current) player.stop();
    else if (/^[0-9]$/.test(e.key) && !typing(e) && !foreignOnTop() && !tv.searching && !contextMenu.entries.length && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      dial.type(e.key, (n) => store.dialChannel(n, (item) => tv.watch(item)));
    }
  }

  onMount(() => {
    if (ANDROID) device.immersive(true);
    const stop = startFocus(ANDROID ? () => device.showKeyboard() : undefined);
    device.onBack = goBack;
    addEventListener('keydown', onkeydown);
    void fit();
    const unlisten = ANDROID ? null : getCurrentWindow().onResized(() => void fit());
    return () => {
      stop();
      device.onBack = null;
      removeEventListener('keydown', onkeydown);
      void unlisten?.then((off) => off());
      if (ANDROID) device.immersive(false);
      else void options.applyZoom();
    };
  });

  $effect(() => {
    if (ready) void enter();
  });

  // A channel asked for from elsewhere: a reminder, the last one watched at launch.
  $effect(() => {
    const id = nav.focusChannel;
    if (!id || !ready) return;
    const item = store.find(id);
    if (!item && store.loading.size) return;
    nav.focusChannel = null;
    if (item) tv.watch(item);
  });

  $effect(() => {
    if (tv.page && !store.has(tv.page.item)) tv.page = null;
  });

  // Nothing came to the screen to say so: a stream that failed before the player opened.
  let failures = player.failures;
  $effect(() => {
    if (player.failures === failures) return;
    failures = player.failures;
    untrack(() => { if (!player.expanded) player.announce(); });
  });

  async function go(section: typeof nav.section) {
    nav.focusChannel = null;
    nav.section = section;
    await enter();
  }
  // Back from the player: on what it was opened from.
  let opener: Element | null = null;
  $effect.pre(() => {
    if (player.expanded) {
      opener = document.activeElement;
      return;
    }
    const back = opener;
    opener = null;
    if (back instanceof HTMLElement) void tick().then(() => { if (back.isConnected && back !== document.body && layer().contains(back)) focusOn(back); });
  });
  // Docked, the keyboard moves the page by itself. Floating, it covers the lower part of it and does not say how much.
  $effect(() => {
    const field = document.activeElement;
    const root = document.documentElement;
    if (!device.keyboard || !(field instanceof HTMLInputElement) || parseFloat(root.style.getPropertyValue('--inset-keyboard'))) return;
    const hidden = Math.ceil(field.getBoundingClientRect().bottom - innerHeight * 0.52);
    if (hidden <= 0) return;
    document.body.style.translate = `0 ${-hidden}px`;
    return () => (document.body.style.translate = '');
  });
  // The remote does not leave what is on top: a card or a reminder under it could not be reached.
  $effect(() => {
    if (contextMenu.entries.length || device.keyboard || unlocking || (!player.expanded && (tv.page || tv.searching))) return player.reserve();
  });
  $effect(() => {
    void [unlocking, nav.section, tv.page, tv.searching, panels.settings, contextMenu.entries, player.expanded, device.keyboard, sync.joinOpen];
    dial.cancel();
  });
  onDestroy(() => dial.cancel());
</script>

<div class="tv" class:hidden={player.expanded} use:closes={leave}>
  <TvRail bind:element={rail} onpick={() => { nav.focusChannel = null; void enter(); }} />
  <main data-focus-group data-focus-default>
    {#if !device.playStore && playback.state?.access === 'trial' && !panels.settings && nav.section === 'home'}
      <div class="trial">{playback.label} · {t('No automatic charge')}</div>
    {/if}
    {#if trial && !panels.settings && nav.section === 'home'}
      <div class="trial">{trial} · {t('No automatic charge')}</div>
    {/if}
    {#if panels.settings}
      <TvSettings {access} {trial} />
    {:else if nav.section === 'sources'}
      <div class="shared"><SourcesView /></div>
    {:else if !ready}
      <p class="starting">{t('Loading…')}</p>
    {:else if !store.sources.length && !(nav.section === 'live' && sync.following)}
      <div class="empty">
        <h1 class="display">{noSource().title}</h1>
        <p>{noSource().text}</p>
        <button class="tv-pill" data-focus-default onclick={() => void go('sources')}>{noSource().action}</button>
      </div>
    {:else if nav.section === 'home'}
      <TvHome />
    {:else if nav.section === 'live'}
      <TvLive />
    {:else if nav.section === 'guide'}
      <TvGuide />
    {:else if nav.section === 'movies'}
      <TvBrowse kind="movies" />
    {:else}
      <TvBrowse kind="series" />
    {/if}
  </main>

  {#if tv.searching}<TvSearch />{/if}
  {#if tv.page?.kind === 'movie'}
    {#key tv.page.item.id}<TvMoviePage item={tv.page.item} />{/key}
  {:else if tv.page?.kind === 'series'}
    {#key tv.page.item.id}<TvSeriesPage item={tv.page.item} />{/key}
  {/if}
</div>

{#if player.expanded}<TvPlayer />{/if}
<TvMenu />
{#if device.playStore}<TvUnlock bind:open={unlocking} bind:current={access} />{/if}

{#if dial.digits}
  <div class="dial mono">
    {#if store.sources.length > 1}<small>{store.sourceLabel}</small>{/if}
    {dial.digits}
  </div>
{/if}

<style>
  .tv {
    position: relative;
    height: 100vh;
    display: flex;
    overflow: hidden;
  }
  .tv.hidden {
    visibility: hidden;
  }
  main {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .trial {
    padding: var(--safe-y) var(--safe-x) 0 14px;
    color: var(--accent);
    font-size: 15px;
    font-weight: 600;
  }
  .shared {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: var(--safe-y) var(--safe-x) 0 4px;
  }
  .shared :global(.sources) {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.08fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 18px;
    padding: 6px 6px var(--safe-y);
  }
  .shared :global(.sources > [data-focus-scroll='cards']) {
    box-sizing: border-box;
    scrollbar-width: none;
    scroll-padding: 76px 0;
    padding: 5px;
  }
  .shared :global(.side > *) {
    flex-shrink: 0;
  }
  .shared :global(.rows .row) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto auto;
    gap: 6px;
    padding: 12px 16px;
    border-radius: var(--r-m);
  }
  .shared :global(.rows .resting) {
    grid-template-columns: minmax(0, 1fr) auto auto;
  }
  .shared :global(.rows .text) {
    display: contents;
  }
  .shared :global(.rows .text > :not(.name)) {
    grid-column: 1 / -1;
    order: 1;
    overflow-wrap: anywhere;
  }
  .shared :global(.toggle) {
    width: fit-content;
  }
  .shared :global(.row > button) {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--raised);
    color: var(--soft);
  }
  .shared :global(.sources :is(button, input, a):focus) {
    outline: 3px solid var(--lit);
    outline-offset: 2px;
  }
  .shared :global(.sources .row .toggle:focus),
  .shared :global(.sources .reduced input:focus) {
    outline: none;
  }
  .shared :global(.sources .kinds) {
    flex-wrap: wrap;
  }
  .starting {
    margin: auto;
    font-size: 16px;
    color: var(--muted);
  }
  .empty {
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    padding-bottom: 40px;
    text-align: center;
  }
  .empty h1 {
    margin: 0;
    font-size: 34px;
  }
  .empty p {
    margin: 0 0 10px;
    font-size: 16px;
    color: var(--muted);
  }
  .dial small {
    display: block;
    font: 600 15px var(--title);
    max-width: 290px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--accent);
  }
  .dial {
    text-align: right;
    position: fixed;
    top: var(--safe-y);
    right: var(--safe-x);
    z-index: 80;
    padding: 6px 18px;
    border-radius: var(--r-m);
    background: rgb(9 11 16 / 0.85);
    font-size: 44px;
    pointer-events: none;
  }
</style>
