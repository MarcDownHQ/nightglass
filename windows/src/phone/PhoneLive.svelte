<script lang="ts">
  import { plural, t } from '../lib/i18n.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import PhoneChannelRow from './PhoneChannelRow.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { phone } from './state.svelte';

  /** Every channel, one category at a time. */
  const tabs = phone.tabs;

  $effect(() => tabs.settle());
</script>

<PhoneTopBar title={t('Live')} detail={plural(tabs.list.length, '{n} channel', '{n} channels')} />
<PhoneChips label={t('Categories')} entries={tabs.tabs} selected={tabs.tab} onpick={(id) => (tabs.tab = id)} />

{#if tabs.list.length}
  {#key tabs.tab}
    <VirtualList items={tabs.list} rowHeight={68} key={(c) => c.id}>
      {#snippet row(item)}
        <PhoneChannelRow
          {item}
          playing={tabs.isPlaying(item)}
          starred={tabs.starred(item.id)}
          onstar={tabs.starList ? () => tabs.toggleStar(item.id) : undefined}
          onpick={() => phone.watch(item, { title: tabs.caption, list: tabs.list })}
        />
      {/snippet}
    </VirtualList>
  {/key}
{:else if tabs.listId}
  <p class="ph-note">{t('No favourite here yet. Hold a channel to add it to this list.')}</p>
{:else}
  <p class="ph-note">{t('No channel in this list.')}</p>
{/if}
