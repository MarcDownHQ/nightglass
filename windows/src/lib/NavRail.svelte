<script lang="ts">
  import { prefs } from './prefs';
  import { MediaQuery } from 'svelte/reactivity';
  import { ANDROID, MAC, t } from './i18n.svelte';
  import { nav, type Section } from './nav.svelte';
  import { panels } from './dialogs.svelte';
  import { player } from './player.svelte';
  import { multiview } from './tilesState.svelte';

  const compact = new MediaQuery('(max-width: 1120px), (max-height: 650px)');
  let collapsed = $state(prefs.json('railCollapsed', false));
  const iconsOnly = $derived(compact.current || collapsed);

  function toggle() {
    collapsed = !collapsed;
    prefs.setJson('railCollapsed', collapsed);
  }

  /** Segoe Fluent Icons glyph per screen. */
  const MAIN: { id: Section; title: string; glyph: string }[] = [
    { id: 'home', title: 'Home', glyph: '' },
    { id: 'live', title: 'Live', glyph: '' },
    { id: 'guide', title: 'Guide', glyph: '' },
    { id: 'movies', title: 'Movies', glyph: '' },
    { id: 'series', title: 'Series', glyph: '' },
  ];

  function show(section: Section) {
    nav.section = section;
    if (multiview.open) void multiview.close();
    void player.collapse();
  }
</script>

{#snippet item(id: Section, title: string, glyph: string)}
  <button class="item" title={t(title)} aria-label={t(title)} class:on={nav.section === id && !multiview.open} aria-current={nav.section === id && !multiview.open ? 'page' : undefined} onclick={() => show(id)}>
    <span aria-hidden="true" class="icon">{glyph}</span>{#if !iconsOnly}{t(title)}{/if}
  </button>
{/snippet}

<nav aria-label={t('Main navigation')} class:mac={MAC} class:compact={iconsOnly} data-tauri-drag-region>
  <div class="brand" aria-hidden="true" data-tauri-drag-region>
    <svg width="22" height="22" viewBox="0 0 24 24"><path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z" fill="var(--accent)" /></svg>
  </div>
  {#each MAIN as s (s.id)}{@render item(s.id, s.title, s.glyph)}{/each}
  {#if !ANDROID}
    <button class="item" aria-label={t('Multi-view')} class:on={multiview.open} aria-current={multiview.open ? 'page' : undefined} title={t('Multi-view: 2 or 4 channels at once (V)')} onclick={() => void multiview.show()}>
      <span aria-hidden="true" class="icon">&#xF0E2;</span>{#if !iconsOnly}{t('Multi-view')}{/if}
    </button>
  {/if}
  <div class="spacer" data-tauri-drag-region></div>
  {#if !compact.current}
    <button class="item fold" title={collapsed ? t('Show labels') : t('Hide labels')} aria-label={collapsed ? t('Show labels') : t('Hide labels')} onclick={toggle}>
      <span aria-hidden="true" class="icon">{collapsed ? '' : ''}</span>
    </button>
  {/if}
  {@render item('sources', 'Sources', '')}
  <button class="item" aria-label={t('Settings')} title={t('Settings')} onclick={() => (panels.settings = true)}><span aria-hidden="true" class="icon">&#xE713;</span>{#if !iconsOnly}{t('Settings')}{/if}</button>
</nav>

<style>
  nav {
    flex: none;
    overflow-y: auto;
    scrollbar-width: thin;
    width: 84px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 14px 0 16px;
    border-right: 1px solid var(--border);
  }
  /* Below the traffic lights. */
  nav.mac {
    padding-top: 40px;
  }
  .brand {
    width: 40px;
    height: 40px;
    margin-bottom: 14px;
    border-radius: 12px;
    background: var(--raised);
    display: grid;
    place-items: center;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .item {
    width: 76px;
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 10px 0 9px;
    border-radius: 12px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    transition: background 0.15s, color 0.15s;
  }
  .item .icon {
    font-size: 20px;
  }
  .item:hover {
    background: var(--raised);
    color: var(--text);
  }
  .item.on {
    background: var(--raised);
    color: var(--text);
  }
  .item.on .icon {
    color: var(--accent);
  }
  .fold .icon { font-size: 13px; }
  .compact { width: 56px; padding-bottom: 8px; }
  .compact .item { width: 40px; padding: 10px 0; }
  .compact .brand { margin-bottom: 6px; }
  @media (max-height: 650px) {
    nav { padding-top: 8px; gap: 2px; }
    .compact .item { padding: 8px 0; }
  }
  @media (max-height: 410px) {
    nav { padding-top: 5px; gap: 1px; }
    .brand { display: none; }
    .compact .item { padding: clamp(3px, calc(6vh - 12px), 8px) 0; }
  }
  @media (max-width: 560px) {
    .compact { width: 46px; }
  }
</style>
