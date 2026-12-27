<script lang="ts">
  import { t } from './i18n.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { dialogFocus, dismisses, epgMatch } from './dialogs.svelte';
  import { library } from './library.svelte';
  import { fold } from './lineup';
  import { sourceCacheKey } from './models';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { displayName } from './theme';
  import VirtualList from './VirtualList.svelte';

  /** A channel the guide doesn't match: pick its guide channel among the ones the source's XMLTV describes. */
  let channels = $state.raw<[string, string][]>([]);
  let loading = $state(false);
  let query = $state('');
  let input: HTMLInputElement | undefined = $state();

  const item = $derived(epgMatch.item);
  const current = $derived(item ? (library.epgOverrides[item.id] ?? null) : null);

  $effect(() => {
    const it = item;
    if (!it) return;
    query = displayName(it.channel.name);
    loading = true;
    invoke<[string, string][]>('guide_channels', { id: sourceCacheKey(it.source) })
      .then((list) => epgMatch.item === it && (channels = list))
      .catch(() => (channels = []))
      .finally(() => (loading = false));
    queueMicrotask(() => input?.select());
  });

  const hits = $derived.by(() => {
    const words = fold(query).split(/\s+/).filter(Boolean);
    if (!words.length) return channels;
    return channels.filter(([id, name]) => {
      const text = fold(`${name} ${id}`);
      return words.every((w) => text.includes(w));
    });
  });

  function choose(id: string | null) {
    if (!item) return;
    library.setEpgOverride(item.id, id);
    store.reloadGuide(item.source);
    player.notify(id ? t('Guide matched: {id}', { id }) : t('Back to the playlist’s guide id'));
    epgMatch.item = null;
  }

  let dialog = $state<HTMLElement>();

  function onkeydown(e: KeyboardEvent) {
    if (dismisses(e, dialog)) {
      epgMatch.item = null;
      e.preventDefault();
      e.stopPropagation();
    }
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

{#if item}
  <div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && (epgMatch.item = null)}>
    <div class="dialog" bind:this={dialog} role="dialog" aria-label={t('Match the guide…')} use:dialogFocus>
      <header>
        <h2>{t('Guide for {name}', { name: displayName(item.channel.name) })}</h2>
        <button class="icon close" aria-label={t('Close')} title={t('Close (Esc)')} onclick={() => (epgMatch.item = null)}>&#xE8BB;</button>
      </header>
      <p class="hint">
        {t('Playlist id:')} <span class="mono">{item.channel.epgId ?? t('none')}</span>
        {#if current}{t('· matched by hand:')} <span class="mono">{current}</span>
          <button class="link" onclick={() => choose(null)}>{t('Undo')}</button>{/if}
      </p>
      <input bind:this={input} bind:value={query} placeholder={t('Search the guide’s channels')} spellcheck="false" />
      <div class="list">
        {#if loading}
          <p class="note">{t('Loading…')}</p>
        {:else if !channels.length}
          <p class="note">{t('This source has no guide yet, or it has not loaded. Add an XMLTV URL to the source, or wait for it to load.')}</p>
        {:else if !hits.length}
          <p class="note">{t('No guide channel matches.')}</p>
        {:else}
          <VirtualList items={hits} rowHeight={44} key={([id]) => id} row={hit} />
        {/if}
      </div>
    </div>
  </div>
{/if}

{#snippet hit([id, name]: [string, string])}
  <button class="hit" class:on={id === current} title={id === name ? name : `${name} · ${id}`} onclick={() => choose(id)}>
    <b>{name}</b>
    {#if id !== name}<span class="mono">{id}</span>{/if}
  </button>
{/snippet}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 105;
    display: grid;
    /* Centred on a whole pixel (see .dialog): a half-pixel offset blurs text and moves it off centre. */
    place-items: start center;
    padding-top: round(down, 50vh, 1px);
    background: rgb(10 12 17 / 0.6);
  }
  /* Older Android WebViews ignore both round() declarations. */
  @supports not (padding-top: round(down, 50vh, 1px)) {
    .scrim {
      place-items: center;
    }
  }
  .dialog {
    translate: 0 round(down, -50%, 1px);
    width: min(640px, calc(100vw - 80px));
    height: min(620px, calc(100vh - 120px));
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px 24px;
    border-radius: 14px;
    background: var(--ink);
    border: 1px solid rgb(233 236 242 / 0.1);
  }
  header {
    display: flex;
    align-items: center;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 22px;
  }
  .close {
    padding: 8px;
    font-size: 12px;
    color: var(--dim);
  }
  .hint {
    margin: 0;
    font-size: 14px;
    color: var(--dim);
  }
  .link {
    color: var(--cyan);
  }
  input {
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid rgb(233 236 242 / 0.2);
    background: var(--night);
    color: var(--text);
    font: inherit;
    font-size: 16px;
  }
  input:focus {
    outline: none;
    border-color: var(--cyan);
  }
  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .note {
    margin: 0;
    padding: 12px 4px;
    color: var(--dim);
  }
  /* Name and id on one baseline, the pair centred in the row; the text starts where the field's does. */
  .hit {
    width: 100%;
    height: 100%;
    display: grid;
    grid-auto-flow: column;
    justify-content: start;
    align-content: center;
    align-items: baseline;
    gap: 12px;
    padding: 0 13px;
    border-radius: 6px;
    text-align: left;
  }
  .hit:hover {
    background: rgb(233 236 242 / 0.06);
  }
  .hit.on b {
    color: var(--cyan);
  }
  .hit b {
    font-size: 16px;
    font-weight: 600;
  }
  .hit span {
    direction: rtl;
    font-size: 12px;
    color: var(--dim);
  }
  .dialog {
    overflow-wrap: anywhere;
    overflow-y: auto;
  }
  .hit b, .hit span {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (max-height: 500px) {
    .dialog {
      height: calc(100vh - 56px);
      padding: 14px 16px;
      gap: 8px;
    }
    .list {
      min-height: 88px;
    }
  }
</style>
