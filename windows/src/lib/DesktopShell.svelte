<script lang="ts">
  import { MAC, mod, t } from './i18n.svelte';
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
  import { onMount, tick } from 'svelte';
  import { confirmDrop } from './pluginFiles';
  import CastDialog from './CastDialog.svelte';
  import ContextMenu from './ContextMenu.svelte';
  import EpgMatchDialog from './EpgMatchDialog.svelte';
  import GuideView from './GuideView.svelte';
  import HelpDialog from './HelpDialog.svelte';
  import HomeView from './HomeView.svelte';
  import { covered, panels } from './dialogs.svelte';
  import { options } from './options.svelte';
  import SettingsDialog from './SettingsDialog.svelte';
  import { LiveTabs } from './liveTabs.svelte';
  import LiveView from './LiveView.svelte';
  import MoviesView from './MoviesView.svelte';
  import { multiview } from './tilesState.svelte';
  import MultiView from './MultiView.svelte';
  import { library } from './library.svelte';
  import { dial, nav, SECTIONS, typing } from './nav.svelte';
  import OrganizeDialog from './OrganizeDialog.svelte';
  import { player } from './player.svelte';
  import PlayerScreen from './PlayerScreen.svelte';
  import SearchPalette from './SearchPalette.svelte';
  import SeriesView from './SeriesView.svelte';
  import SyncCard from './SyncCard.svelte';
  import SourcesView from './SourcesView.svelte';
  import { store } from './store.svelte';
  import NavRail from './NavRail.svelte';
  import TitleBar from './TitleBar.svelte';
  import ResizeEdges from './ResizeEdges.svelte';
  import { sync } from './sync.svelte';

  /** The interface of a computer: a window, a mouse and a keyboard. */
  let { ready }: { ready: boolean } = $props();

  const win = getCurrentWebviewWindow();
  // Live, fullscreen and Multi-view share the same list and filter.
  const live = new LiveTabs();

  async function onkeydown(e: KeyboardEvent) {
    if (dial.choice) return;
    const n = Number(e.key);
    // Search gives way to another page. A window asking for something, or a menu, does not.
    const held = covered('.palette, [data-layer]');
    if (mod(e) && e.key === '.') player.stop();
    else if (held && ((mod(e) && ((n >= 1 && n <= SECTIONS.length) || e.key.toLowerCase() === 'k')) || (e.key === 'F1' && !panels.help))) e.preventDefault();
    else if (mod(e) && n >= 1 && n <= SECTIONS.length) {
      nav.searching = false;
      nav.section = SECTIONS[n - 1].id;
      if (multiview.open) void multiview.close();
      void player.collapse();
    } else if (mod(e) && e.key.toLowerCase() === 'k') nav.searching = !nav.searching;
    else if (e.key === 'F11') await win.setFullscreen(!(await win.isFullscreen()));
    else if (mod(e) && (e.key === '+' || e.key === '=')) options.stepZoom(0.1);
    else if (mod(e) && e.key === '-') options.stepZoom(-0.1);
    else if (mod(e) && e.key === '0') options.set('zoom', 1);
    else if (e.key === 'F1' || (e.key === '?' && !typing(e) && (panels.help || !covered('[data-layer]')))) panels.help = !panels.help;
    else if (e.ctrlKey || e.altKey || e.metaKey || covered() || typing(e) || e.defaultPrevented) return;
    else if (e.key === '+' || e.key === '=') player.setVolume(library.volume + 5);
    else if (e.key === '-') player.setVolume(library.volume - 5);
    else if (e.key.toLowerCase() === 'm') player.toggleMute();
    else if (e.key.toLowerCase() === 'y' && sync.hosting) sync.stop();
    else if (e.key.toLowerCase() === 'y' && sync.canHost) void sync.host();
    else if (e.key.toLowerCase() === 'j' && sync.status?.state === 'desynced') sync.resync();
    else if (e.key.toLowerCase() === 'j' && !sync.status) sync.joinOpen = true;
    else return;
    e.preventDefault();
    if (multiview.open) void multiview.applySound();
  }

  let sources = $state<SourcesView>();
  let dragging = $state(false);
  let confirming = false;

  async function drop(paths: string[]) {
    if (confirming) return;
    confirming = true;
    try {
      const files = await confirmDrop(paths);
      if (!files.length) return;
      nav.searching = false;
      nav.section = 'sources';
      await tick();
      sources?.drop(files);
    } catch (e) {
      player.notify(e instanceof Error ? e.message : String(e));
    } finally {
      confirming = false;
    }
  }

  onMount(() => {
    void options.applyZoom();
    let active = true;
    const listen = win.onDragDropEvent(({ payload }) => {
      if (!active || payload.type === 'over') return;
      dragging = false;
      if (!ready || sources?.installing() || player.expanded || multiview.open || document.querySelector('[role=dialog]')) return;
      if (payload.type === 'enter') dragging = payload.paths.some((path) => path.endsWith('.wasm'));
      if (payload.type === 'drop') void drop(payload.paths);
    }).catch(() => {
      if (active) player.notify(t('Drag and drop is unavailable. Use Sources → Plugins → From a file.'));
    });
    return () => {
      active = false;
      void listen.then((unlisten) => unlisten?.()).catch(() => {});
    };
  });
</script>

<svelte:window {onkeydown} />
<CastDialog />

<!-- Stays mounted under the fullscreen player, so the screens keep their category and scroll. -->
<div class="app" class:hidden={player.expanded}>
  <NavRail />
  <div class="main">
    <TitleBar />
    <div class="reminder-room"></div>
    {#if multiview.open}
      <MultiView {live} />
    {:else if nav.section === 'sources'}
      <SourcesView bind:this={sources} />
    {:else if ready && !store.sources.length && !(nav.section === 'live' && sync.following)}
      <div class="empty">
        <h1>{t('No source yet')}</h1>
        <p>{t('Add an M3U playlist, an Xtream account or a Stalker portal.')}</p>
        <button class="primary" onclick={() => (nav.section = 'sources')}>{t('Add a source')}</button>
        {#if !sync.status}<button class="join" onclick={() => (sync.joinOpen = true)}>{t('Join a sync')}</button>{/if}
      </div>
    {:else if ready}
      {#if nav.section === 'home'}
        <HomeView />
      {:else if nav.section === 'live'}
        <LiveView {live} />
      {:else if nav.section === 'guide'}
        <GuideView />
      {:else}
        <div class="library">
          {#if nav.section === 'movies'}<MoviesView />{:else}<SeriesView />{/if}
        </div>
      {/if}
    {:else}
      <p class="starting">{t('Loading…')}</p>
    {/if}
    <SyncCard bar />
  </div>
</div>

{#if player.expanded}
  <PlayerScreen {live} />
{/if}

<!-- macOS keeps its native frame, which resizes on its own: tao cannot start a resize drag there. -->
{#if !MAC}<ResizeEdges />{/if}

{#if nav.searching}
  <SearchPalette />
{/if}

{#if panels.settings}<SettingsDialog />{/if}
{#if panels.help}<HelpDialog />{/if}
<OrganizeDialog />
<EpgMatchDialog />
<ContextMenu />

{#if dragging}
  <div class="drop" role="status">{t('Drop to install plugins')}</div>
{/if}

<style>
  .drop {
    position: fixed;
    inset: 12px;
    z-index: 110;
    display: grid;
    place-items: center;
    border: 2px dashed var(--accent);
    border-radius: 18px;
    background: rgb(9 11 16 / 85%);
    color: var(--text);
    font-size: 24px;
    pointer-events: none;
  }
  .app {
    position: relative;
    height: 100vh;
    display: flex;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .reminder-room {
    display: none;
    flex: none;
    height: 48px;
  }
  /* A small window with a large interface: a reminder would cover what the page says and its buttons. */
  @media (max-height: 420px), (max-width: 679px) {
    :global(:root:has(.banners:not(.over))) .reminder-room {
      display: block;
    }
  }
  .library {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .app.hidden {
    visibility: hidden;
  }
  .starting {
    margin: auto;
    font-size: 15px;
    color: var(--muted);
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: safe center;
    gap: min(18px, 3vh);
    padding: 12px 16px min(64px, 6vh);
    overflow-y: auto;
    text-align: center;
  }
  .empty h1 {
    margin: 0;
    font-size: clamp(24px, 6vw, 44px);
  }
  .empty p {
    margin: 0;
    font-size: 16px;
    color: var(--dim);
  }
  .primary {
    margin-top: 8px;
    padding: 10px 22px;
    border-radius: 10px;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 18px;
    font-weight: 700;
  }
  .join {
    padding: 8px 16px;
    border-radius: 10px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  .join:hover {
    background: var(--hover);
  }
</style>
