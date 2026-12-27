<script lang="ts">
  import FilteredOut from '../lib/FilteredOut.svelte';
  import { plural, t } from '../lib/i18n.svelte';
  import { store } from '../lib/store.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import PhoneChannelRow from './PhoneChannelRow.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { phone } from './state.svelte';

  /** Every channel, one category at a time. */
  const tabs = phone.tabs;

  $effect(() => tabs.settle());
</script>

<PhoneTopBar title={t('Live')} detail={store.filling && !tabs.filtered.length ? t('Loading…') : plural(tabs.filtered.length, '{n} channel', '{n} channels')} />
<div class="narrow">
<div class="filter">
  <input type="search" bind:value={tabs.query} placeholder={t('Filter channels')} aria-label={t('Filter channels')} />
  {#if tabs.query}<button class="ph-icon" aria-label={t('Clear')} onclick={() => (tabs.query = '')}>&#xE711;</button>{/if}
</div>
<PhoneChips label={t('Categories')} entries={tabs.tabs} selected={tabs.tab} onpick={(id) => (tabs.tab = id)} />
</div>

{#if tabs.filtered.length}
  {#key tabs.scrollKey}
    <VirtualList items={tabs.filtered} rowHeight={68} key={(c) => c.id}>
      {#snippet row(item)}
        <PhoneChannelRow
          {item}
          playing={tabs.isPlaying(item)}
          starred={tabs.starred(item.id)}
          onstar={tabs.starList ? () => tabs.toggleStar(item.id) : undefined}
          onpick={() => phone.watch(item, { title: tabs.caption, list: tabs.filtered })}
        />
      {/snippet}
    </VirtualList>
  {/key}
{:else if tabs.query}
  <p class="ph-note">{t('Nothing matches.')}</p>
{:else if tabs.listId}
  <p class="ph-note">{t('No favorite here yet. Hold a channel to add it to this list.')}</p>
{:else if store.filteredOut}
  <div class="whole"><FilteredOut note="ph-note" button="ph-btn primary" /></div>
{:else}
  <p class="ph-note">{store.filling ? t('Loading your sources…') : t('No channel in this list.')}</p>
{/if}

<style>
  .whole {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  @media (max-height: 420px) {
    .whole :global(> div) {
      padding-block: 8px 16px;
    }
  }
  .filter {
    flex: none;
    position: relative;
    margin: 0 var(--gutter) 8px;
  }
  .filter button {
    position: absolute;
    inset: 0 0 0 auto;
    height: 100%;
    font-size: 13px;
  }
  .filter input {
    box-sizing: border-box;
    width: 100%;
    min-height: 44px;
    padding: 8px 14px;
    appearance: none;
    border: 1px solid var(--border);
    color: var(--text);
    background: var(--raised);
    border-radius: 12px;
  }
  .filter input:not(:placeholder-shown) {
    padding-right: 48px;
  }
  .filter input::-webkit-search-cancel-button {
    display: none;
  }
  .narrow {
    flex: none;
    display: flex;
    flex-direction: column;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    .narrow {
      flex-direction: row;
      align-items: flex-start;
    }
    .filter {
      width: 220px;
      margin: 2px 0 8px var(--gutter);
    }
    .narrow :global(.chips) {
      flex: 1;
      min-width: 0;
    }
  }
</style>
