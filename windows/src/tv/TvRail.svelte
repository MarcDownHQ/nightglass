<script lang="ts">
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { panels } from '../lib/dialogs.svelte';
  import { t } from '../lib/i18n.svelte';
  import { nav, type Section } from '../lib/nav.svelte';
  import { player } from '../lib/player.svelte';
  import { displayName } from '../lib/theme';
  import { tv } from './state.svelte';

  /** The menu down the left edge: icons until the focus comes to it, then their names over the screen. */
  let { element = $bindable(), onpick }: { element?: HTMLElement; onpick: () => void } = $props();

  const MAIN: { id: Section; title: string; glyph: string }[] = [
    { id: 'home', title: 'Home', glyph: '' },
    { id: 'live', title: 'Live', glyph: '' },
    { id: 'guide', title: 'Guide', glyph: '' },
    { id: 'movies', title: 'Movies', glyph: '' },
    { id: 'series', title: 'Series', glyph: '' },
  ];

  const playing = $derived(player.current && !player.expanded ? player.current : null);

  function pick(id: Section) {
    panels.settings = false;
    nav.section = id;
    onpick();
  }
</script>

<nav class="rail" bind:this={element} data-focus-group data-focus-wall="up down left" aria-label={t('Menu')}>
  <div class="panel">
    <button class="item" onclick={() => (tv.searching = true)}>
      <span class="icon">&#xE721;</span><span class="label">{t('Search')}</span>
    </button>
    {#if playing}
      <button class="item now" onclick={() => void player.expand()}>
        {#if playing.item}
          <span class="logo"><ChannelLogo channel={playing.item.channel} size={28} /></span>
        {:else}
          <span class="icon">&#xE768;</span>
        {/if}
        <span class="label"><small>{t('Playing')}</small>{displayName(playing.title)}</span>
      </button>
    {/if}
    <div class="gap"></div>
    {#each MAIN as s (s.id)}
      {@const current = !panels.settings && nav.section === s.id}
      <button class="item" aria-current={current ? 'page' : undefined} onclick={() => pick(s.id)}>
        <span class="icon">{s.glyph}</span><span class="label">{t(s.title)}</span>
      </button>
    {/each}
    <div class="spacer"></div>
    <button class="item" aria-current={!panels.settings && nav.section === 'sources' ? 'page' : undefined} onclick={() => pick('sources')}>
      <span class="icon">&#xE8F1;</span><span class="label">{t('Sources')}</span>
    </button>
    <button
      class="item"
      aria-current={panels.settings ? 'page' : undefined}
      onclick={() => {
        panels.settings = true;
        onpick();
      }}
    >
      <span class="icon">&#xE713;</span><span class="label">{t('Settings')}</span>
    </button>
  </div>
</nav>

<style>
  .rail {
    position: relative;
    flex: none;
    width: var(--rail);
    z-index: 5;
  }
  .panel {
    position: absolute;
    inset: 0 auto 0 0;
    width: var(--rail);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: var(--safe-y) 12px var(--safe-y) 20px;
    overflow: hidden;
    transition:
      width 160ms cubic-bezier(0.2, 0.8, 0.3, 1),
      background-color 160ms;
  }
  .rail:focus-within .panel {
    width: 230px;
    background: var(--surface);
    box-shadow: 24px 0 60px rgb(0 0 0 / 0.6);
  }
  .item {
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    height: 44px;
    padding: 0 12px;
    border-radius: var(--r-m);
    color: var(--muted);
    font-size: 16px;
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
    outline: none;
  }
  .item .icon {
    flex: none;
    width: 20px;
    font-size: 20px;
    text-align: center;
  }
  .logo {
    flex: none;
    margin: 0 -4px;
  }
  .label {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    opacity: 0;
    transition: opacity 120ms;
  }
  .label small {
    font-size: 11px;
    font-weight: 500;
    color: var(--live);
  }
  .rail:focus-within .label {
    opacity: 1;
  }
  .item[aria-current='page'] {
    color: var(--text);
    background: var(--raised);
  }
  .rail:not(:focus-within) .item[aria-current='page'] {
    color: var(--accent);
    background: var(--accent-wash);
  }
  .item:focus {
    background: var(--lit);
    color: var(--lit-ink);
  }
  .item:focus small {
    color: #c22a20;
  }
  .gap {
    height: 14px;
  }
  .spacer {
    flex: 1;
  }
</style>
