<script lang="ts">
  import { playback } from './access.svelte';
  import { MAC, t } from './i18n.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Menu from './Menu.svelte';
  import { nav, SECTIONS } from './nav.svelte';
  import { unlock } from './parental';
  import { store } from './store.svelte';
  import { updater } from './updater.svelte';
  import { library } from './library.svelte';
  import { multiview } from './tilesState.svelte';

  const win = getCurrentWindow();
  const ALL = '';
  const percent = $derived(updater.progress === null ? null : Math.round(updater.progress * 100));
  const updating = $derived(percent === null ? undefined : t('Updating {percent}%', { percent }));

  const title = $derived(multiview.open ? t('Multi-view') : t(SECTIONS.find((s) => s.id === nav.section)?.title ?? ''));
  const choices = $derived([
    { id: ALL, name: t('All sources'), selected: store.visibleSources.length !== 1 },
    ...store.sources.map((s) => ({ id: s.id, name: s.name, selected: store.activeSource === s.id })),
  ]);

  async function lock() {
    if (library.unlocked) {
      library.unlocked = false;
      return;
    }
    await unlock();
  }
</script>

<header class:mac={MAC} data-tauri-drag-region>
  <h1 class="display" data-tauri-drag-region>{title}</h1>
  {#if store.loading.size}<span class="loading">{t('Loading…')}</span>{/if}
  <div class="spacer" data-tauri-drag-region></div>
  {#if playback.state && playback.state.access !== 'owned'}
    <button class="pill access" title={playback.label} onclick={() => { playback.open = true; }}><span>{playback.label}</span></button>
  {/if}
  {#if updater.available}
    <button
      class="pill update"
      disabled={updater.busy}
      aria-label={updating ?? t('Update {version}', { version: updater.available.version })}
      title={updater.error ?? updating ?? t('Install version {version}; Nightglass restarts', { version: updater.available.version })}
      onclick={() => updater.install()}
    >
      <span aria-hidden="true" class="icon" class:installing={updating}>&#xE896;</span>
      <span class="version">{updating ?? t('Update {version}', { version: updater.available.version })}</span>
      {#if percent !== null}<span class="percent mono">{percent}%</span>{/if}
    </button>
  {/if}
  {#if library.pinHash && library.lockedGroups.size}
    <button class="pill square" class:open={library.unlocked} onclick={lock} aria-label={library.unlocked ? t('Lock the PIN categories again') : t('Show the categories behind the PIN')} title={library.unlocked ? t('Lock the PIN categories again') : t('Show the categories behind the PIN')}>
      <span aria-hidden="true" class="icon">{library.unlocked ? '' : ''}</span>
    </button>
  {/if}
  {#if store.sources.length > 1}
    <Menu label={t('Source')} items={choices} onpick={(id) => store.setActive(id || null)} title={t('Choose the source to show')}>
      {#snippet trigger()}
        <span class="pill"><span class="dot"></span><span class="name">{store.sourceLabel}</span><span aria-hidden="true" class="icon chevron">&#xE70D;</span></span>
      {/snippet}
    </Menu>
  {/if}
  <button class="pill search" aria-label={t('Search')} title={t('Search')} onclick={() => (nav.searching = true)}>
    <span aria-hidden="true" class="icon">&#xE721;</span><span class="hint wide">{t('Channels, programs, movies, series')}</span><span class="hint short">{t('Search')}</span><kbd>{t('Ctrl K')}</kbd>
  </button>
  {#if !MAC}<div class="controls">
    <button class="icon" aria-label={t('Minimize')} onclick={() => win.minimize()}>&#xE921;</button>
    <button class="icon" aria-label={t('Maximize')} onclick={() => win.toggleMaximize()}>&#xE922;</button>
    <button class="icon close" aria-label={t('Close')} onclick={() => win.close()}>&#xE8BB;</button>
  </div>{/if}
</header>

<style>
  header {
    flex: none;
    height: 60px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-left: 28px;
    border-bottom: 1px solid var(--border);
  }
  /* No window buttons on the right: the traffic lights are on the left. */
  header.mac {
    padding-right: 20px;
  }
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .loading {
    font-size: 12px;
    color: var(--muted);
    animation: pulse 1.2s ease-in-out infinite alternate;
  }
  @keyframes pulse {
    to {
      opacity: 0.4;
    }
  }
  .pill {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    box-sizing: border-box;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--raised);
    color: var(--soft);
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    transition: background 0.15s, color 0.15s;
  }
  .access { min-width: 64px; }
  .access span { overflow: hidden; text-overflow: ellipsis; }
  .pill:hover {
    background: var(--hover);
    color: #fff;
  }
  .pill .icon {
    font-size: 14px;
  }
  .square {
    flex: none;
    width: 36px;
    padding: 0;
    justify-content: center;
  }
  .square.open,
  .update {
    color: var(--accent);
  }
  .search {
    width: min(390px, 36vw);
    min-width: 42px;
    color: var(--muted);
  }
  .search .hint {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }
  kbd {
    font: inherit;
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 6px;
    background: var(--hover);
  }
  .name {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #5bd69b;
  }
  .chevron {
    font-size: 10px;
    color: var(--muted);
  }
  .controls {
    display: flex;
    align-self: stretch;
    margin-left: 8px;
  }
  .controls button {
    width: 46px;
    font-size: 10px;
    color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .controls button:hover {
    background: rgb(255 255 255 / 0.08);
    color: var(--text);
  }
  .controls .close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .short { display: none; }
  @media (max-width: 960px) {
    .search .wide { display: none; }
    .search .short { display: inline; }
    header { padding-left: 14px; gap: 6px; height: 50px; }
    h1 { font-size: 17px; white-space: nowrap; }
    .name { max-width: 104px; }
    .controls { margin-left: 0; }
    .controls button { width: 36px; }
    .search { width: min(200px, 24vw); }
  }
  .percent { display: none; }
  @media (max-width: 1080px) {
    .version, .loading, kbd, .installing { display: none; }
    .percent { display: inline; font-size: 11px; }
    .update { justify-content: center; padding: 0; width: 36px; }
  }
  @media (max-width: 700px) {
    header { gap: 4px; padding-left: 8px; height: 44px; }
    .search .hint.short { display: none; }
    .search, .square, .update {
      flex: none;
      width: 32px;
      min-width: 0;
      height: 32px;
      justify-content: center;
      padding: 0;
    }
    .controls button { width: 30px; }
    .pill { gap: 5px; }
    .name { max-width: 16vw; }
  }
  @media (max-width: 550px) {
    h1 { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
    .name { display: none; }
    .pill:has(.name) { padding: 0 8px; }
    header.mac { padding-left: 36px; }
  }
</style>
