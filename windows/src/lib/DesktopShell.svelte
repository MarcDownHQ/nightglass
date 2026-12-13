<script lang="ts">
  import { MAC, mod, t } from './i18n.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import ContextMenu from './ContextMenu.svelte';
  import EpgMatchDialog from './EpgMatchDialog.svelte';
  import GuideView from './GuideView.svelte';
  import HelpDialog from './HelpDialog.svelte';
  import HomeView from './HomeView.svelte';
  import { panels } from './dialogs.svelte';
  import { options } from './options.svelte';
  import SettingsDialog from './SettingsDialog.svelte';
  import { LiveTabs } from './liveTabs.svelte';
  import LiveView from './LiveView.svelte';
  import MoviesView from './MoviesView.svelte';
  import { multiview } from './tilesState.svelte';
  import MultiView from './MultiView.svelte';
  import { library } from './library.svelte';
  import { nav, SECTIONS, typing } from './nav.svelte';
  import NeonText from './NeonText.svelte';
  import OrganizeDialog from './OrganizeDialog.svelte';
  import { player } from './player.svelte';
  import PlayerScreen from './PlayerScreen.svelte';
  import SearchPalette from './SearchPalette.svelte';
  import SeriesView from './SeriesView.svelte';
  import SourcesView from './SourcesView.svelte';
  import { store } from './store.svelte';
  import NavRail from './NavRail.svelte';
  import TitleBar from './TitleBar.svelte';
  import ResizeEdges from './ResizeEdges.svelte';
  import { sync } from './sync.svelte';

  /** The interface of a computer: a window, a mouse and a keyboard. */
  let { ready }: { ready: boolean } = $props();

  const win = getCurrentWindow();
  // Browsing another category for a tile should not change the Live list on return.
  const live = new LiveTabs();
  const grid = new LiveTabs();

  async function onkeydown(e: KeyboardEvent) {
    const n = Number(e.key);
    if (mod(e) && e.key === '.') player.stop();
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
    else if (e.key === 'F1' || (e.key === '?' && !typing(e) && !nav.searching)) panels.help = !panels.help;
    else if (e.ctrlKey || e.altKey || e.metaKey || nav.searching || typing(e) || e.defaultPrevented) return;
    else if (e.key === '+' || e.key === '=') player.setVolume(library.volume + 5);
    else if (e.key === '-') player.setVolume(library.volume - 5);
    else if (e.key.toLowerCase() === 'm') player.toggleMute();
    else if (e.key.toLowerCase() === 'y' && sync.hosting) sync.stop();
    else if (e.key.toLowerCase() === 'y' && sync.canHost) void sync.host();
    else if (e.key.toLowerCase() === 'j' && sync.status?.state === 'desynced') sync.resync();
    else if (e.key.toLowerCase() === 'j' && !sync.following) sync.joinOpen = true;
    else return;
    e.preventDefault();
    if (multiview.open) void multiview.applySound();
  }

  onMount(() => {
    void options.applyZoom();
    if (options.startFullscreen) void win.setFullscreen(true);
  });
</script>

<svelte:window {onkeydown} />

<!-- Stays mounted under the fullscreen player, so the screens keep their category and scroll. -->
<div class="app" class:hidden={player.expanded}>
  <NavRail />
  <div class="main">
    <TitleBar />
    {#if multiview.open}
      <MultiView live={grid} />
    {:else if nav.section === 'sources'}
      <SourcesView />
    {:else if ready && !store.sources.length}
      <div class="empty">
        <NeonText text={t('No source yet')} size={44} />
        <p>{t('Add an M3U playlist, an Xtream account or a Stalker portal.')}</p>
        <button class="primary" onclick={() => (nav.section = 'sources')}>{t('Add a source')}</button>
      </div>
    {:else if ready}
      {#if nav.section === 'home'}
        <HomeView />
      {:else if nav.section === 'live'}
        <LiveView {live} />
      {:else if nav.section === 'guide'}
        <GuideView />
      {:else if nav.section === 'movies'}
        <MoviesView />
      {:else}
        <SeriesView />
      {/if}
    {:else}
      <p class="starting">{t('Loading…')}</p>
    {/if}
  </div>
</div>

{#if player.expanded}
  <PlayerScreen />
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

<style>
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
    justify-content: center;
    gap: 18px;
    padding-bottom: 64px;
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
</style>
