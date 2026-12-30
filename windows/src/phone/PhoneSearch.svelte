<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import { onDestroy, onMount } from 'svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { t } from '../lib/i18n.svelte';
  import { categoryLabel } from '../lib/lineup';
  import { Searcher, type Hit, type Kind } from '../lib/searcher.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName } from '../lib/theme';
  import PhonePage from './PhonePage.svelte';
  import { phone } from './state.svelte';

  /** One field across channels, programmes, films and series; what it finds stays above the keyboard. */
  const search = new Searcher();
  let input = $state<HTMLInputElement>();
  const hits = $derived(search.hits);
  const HEADINGS: Record<Kind, string> = { Live: 'Channels', TV: 'Programs', Movie: 'Movies', Series: 'Series' };

  $effect(() => search.watch());
  onMount(() => input?.focus());
  onDestroy(() => search.close());

  const kindOf = (hit: Hit): Kind => (hit.kind === 'More' ? hit.of : hit.kind);

  /** One fact under the name, the one that tells two results apart. */
  function under(hit: Hit): string {
    const group = (g: string | null | undefined) => (g ? categoryLabel(g) : '');
    switch (hit.kind) {
      case 'Live':
        return store.nowNext(hit.item.channel).now?.title ?? group(hit.item.channel.group);
      case 'TV':
        return displayName(hit.item.channel.name);
      case 'Movie':
        return group(hit.item.movie.group);
      case 'Series':
        return group(hit.item.series.group);
      default:
        return '';
    }
  }

  function open(hit: Hit) {
    switch (hit.kind) {
      case 'More':
        return search.expand(hit.of);
      case 'Live':
        return phone.watch(hit.item);
      case 'TV':
        if (search.programme(hit.item, hit.programme)) phone.watch(hit.item);
        return;
      case 'Movie':
        return phone.open({ kind: 'movie', item: hit.item });
      case 'Series':
        return phone.open({ kind: 'series', item: hit.item });
    }
  }
</script>

<PhonePage title={t('Search')}>
  {#snippet heading()}
    <label class="field">
      <span aria-hidden="true" class="icon">&#xE721;</span>
      <input
        bind:this={input}
        bind:value={search.query}
        type="search"
        enterkeyhint="search"
        placeholder={t('Channels, programs, movies, series')}
        aria-label={t('Search')}
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        onkeydown={(e) => e.key === 'Enter' && input?.blur()}
      />
      {#if search.query}
        <button class="ph-icon clear" aria-label={t('Clear')} onclick={() => ((search.query = ''), input?.focus())}>&#xE711;</button>
      {/if}
    </label>
  {/snippet}

  {#if !search.query.trim()}
    <p class="ph-note">{t('Find a channel, a program of the guide, a movie or a series by its name.')}</p>
  {:else if !hits.length}
    <p class="ph-note">{search.busy ? t('Searching…') : t('Nothing found for “{query}”.', { query: search.query.trim() })}</p>
  {:else}
    <div class="hits" class:busy={search.busy}>
      {#each hits as hit, i (hit.key)}
        {#if i === 0 || kindOf(hits[i - 1]) !== kindOf(hit)}<h2>{t(HEADINGS[kindOf(hit)])}</h2>{/if}
        {#if hit.kind === 'More'}
          <button class="all ph-row" onclick={() => open(hit)}>{hit.title}</button>
        {:else}
          <button class="hit ph-row" onclick={() => open(hit)}>
            {#if hit.kind === 'Live' || hit.kind === 'TV'}
              <ChannelLogo channel={hit.item.channel} size={44} />
            {:else}
              {@const poster = hit.kind === 'Movie' ? hit.item.movie.poster : hit.item.series.poster}
              <span class="thumb">{#if artwork.shows(poster)}<img src={artwork.src(poster)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{/if}</span>
            {/if}
            <span class="text">
              <b>{hit.title}</b>
              {#if under(hit)}<small>{under(hit)}</small>{/if}
            </span>
            {#if hit.detail}<span class="detail mono" class:time={hit.kind === 'TV'}>{hit.detail}</span>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</PhonePage>

<style>
  .field {
    flex: 1;
    min-width: 0;
    height: 44px;
    display: flex;
    align-items: center;
    gap: 10px;
    margin-right: 10px;
    padding: 0 4px 0 14px;
    border-radius: 22px;
    background: var(--raised);
  }
  .field:focus-within {
    outline: 2px solid var(--accent);
  }
  .field .icon {
    font-size: 16px;
    color: var(--muted);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
    font-size: 16px;
    user-select: text;
  }
  input:placeholder-shown {
    text-overflow: ellipsis;
  }
  input::placeholder {
    color: var(--faint);
  }
  input::-webkit-search-cancel-button {
    display: none;
  }
  .clear {
    width: 36px;
    height: 36px;
    font-size: 13px;
  }
  .hits {
    padding-bottom: 24px;
    transition: opacity 0.15s;
  }
  .hits.busy {
    opacity: 0.6;
  }
  h2 {
    padding: 18px var(--gutter) 6px;
    font-size: 14px;
    font-weight: 600;
    color: var(--muted);
  }
  .hit {
    width: 100%;
    min-height: 64px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px var(--gutter);
    text-align: left;
  }
  .thumb {
    flex: none;
    width: 44px;
    height: 62px;
    border-radius: 6px;
    background: var(--raised);
    overflow: hidden;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  b {
    font-size: 16px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    font-size: 13px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail {
    flex: none;
    font-size: 13px;
    color: var(--muted);
  }
  .detail.time {
    color: var(--accent);
  }
  .all {
    width: 100%;
    min-height: 48px;
    padding: 0 var(--gutter);
    text-align: left;
    font-size: 15px;
    font-weight: 600;
    color: var(--accent);
  }
</style>
