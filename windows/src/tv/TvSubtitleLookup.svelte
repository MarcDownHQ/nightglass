<script lang="ts">
  import type { Media } from '../lib/handoff';
  import { t } from '../lib/i18n.svelte';
  import { onlineSubs } from '../lib/onlineSubtitles.svelte';
  import { focusOn } from './focus';

  let { media, found }: { media: Media; found: boolean } = $props();
  let query = $state('');
  let toggle: HTMLButtonElement;
  let submit = $state<HTMLButtonElement>();

  function toSearch(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget;
    if (event.key === 'ArrowRight' && submit && !submit.disabled && input.selectionStart === input.value.length) {
      event.preventDefault();
      focusOn(submit);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      search();
    }
  }

  function search() {
    if (!query.trim() || onlineSubs.loading) return;
    focusOn(toggle);
    onlineSubs.searchTitle(media, query.trim());
  }
</script>

<button bind:this={toggle} class="tv-row" role="menuitemcheckbox" aria-checked={onlineSubs.enabled}
  onclick={() => { query = ''; onlineSubs.toggle(media); }}>
  <span class="icon" aria-hidden="true">{onlineSubs.enabled ? '\uE73E' : ''}</span>
  {t('Online subtitles')}
</button>
{#if !onlineSubs.enabled}
  <p>{t('Send titles to Cinemeta and IMDb IDs and episode numbers to OpenSubtitles via Stremio.')}</p>
{:else if onlineSubs.unnumbered}
  <p>{t('Online subtitles need a season and episode number.')}</p>
{:else}
  <div class="search">
    <input bind:value={query} onkeydown={toSearch} aria-label={t('Search by title')} placeholder={t('Search by title')} enterkeyhint="search" maxlength="200" autocomplete="off" spellcheck="false" />
    <button bind:this={submit} class="tv-pill round" aria-label={t('Search')} disabled={!query.trim() || onlineSubs.loading} onclick={search}>
      <span aria-hidden="true" class="icon">&#xE721;</span>
    </button>
  </div>
  {#if onlineSubs.loading}
    <p role="status">{t('Loading…')}</p>
  {:else if onlineSubs.failed}
    <p role="alert">{t('Could not load online subtitles')}</p>
    <button class="tv-pill" role="menuitem" onclick={() => { focusOn(toggle); onlineSubs.retry(media); }}>{t('Retry')}</button>
  {:else if onlineSubs.matches.length}
    <p>{t('Choose the title and year to find subtitles.')}</p>
    {#each onlineSubs.matches as match (match.id)}
      <button class="tv-row match" role="menuitem" onclick={() => { focusOn(toggle); onlineSubs.start(media, match.id); }}>
        <bdi>{match.name}</bdi>
        {#if match.year}<span class="mono">{match.year}</span>{/if}
      </button>
    {/each}
  {:else if onlineSubs.unmatched}
    <p>{t('Title not recognized. Try another spelling or the original title.')}</p>
  {:else if onlineSubs.empty || !found}
    <p>{t('No online subtitles found for this title.')}</p>
  {/if}
{/if}

<style>
  .tv-row { min-height: 46px; font-size: 15px; font-weight: 500; }
  .tv-row .icon { width: 18px; }
  .match { justify-content: space-between; padding-block: 10px; }
  bdi { overflow-wrap: anywhere; }
  .mono { color: var(--muted); }
  p { margin: 8px 14px; color: var(--muted); font-size: 14px; line-height: 1.4; }
  .search { display: flex; align-items: center; gap: 10px; padding: 8px 6px; }
  input {
    min-width: 0;
    flex: 1;
    border: 1px solid var(--border-strong);
    background: var(--raised);
    color: var(--text);
    padding: 10px 12px;
    border-radius: var(--r-m);
    font-size: 15px;
  }
  input::placeholder { color: var(--muted); }
  button:disabled { opacity: 0.45; }
</style>
