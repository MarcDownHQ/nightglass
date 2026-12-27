<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import {nearby} from '../lib/nearby.svelte';
  import { sync } from '../lib/sync.svelte';
  import { phone } from './state.svelte';

  /** The top of a tab: what the screen is, the search, and the way to Sources and Settings. */
  let { title, detail }: { title: string; detail?: string } = $props();

  function more() {
    phone.sheet = {
      title: 'Nightglass',
      entries: [
        { label: t('Sources'), icon: '', action: () => phone.open({ kind: 'sources' }) },
        { label: t('Add a source'), icon: '', action: () => phone.open({ kind: 'add-source' }) },
        ...(!sync.status ? [{ label: t('Join a sync'), icon: '\uE71B', action: () => (sync.joinOpen = true) }] : []),
        ...(sync.canHost && !sync.hosting ? [{ label: t('Watch together'), icon: '\uE716', action: () => void sync.host() }] : []),
        { label: t('Nearby devices'), icon: '\uE772', action: () => nearby.open('devices') },
        { label: t('Settings'), icon: '', action: () => phone.open({ kind: 'settings' }) },
      ],
    };
  }
</script>

<header>
  <div class="text">
    <h1 class="display">{title}</h1>
    {#if detail}<p>{detail}</p>{/if}
  </div>
  <button class="ph-icon" aria-label={t('Search')} onclick={() => phone.open({ kind: 'search' })}>&#xE721;</button>
  <button class="ph-icon" aria-label={t('More')} onclick={more}>&#xE712;</button>
</header>

<style>
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
    min-height: 56px;
    padding: calc(var(--inset-top) + 6px) 6px 4px var(--gutter);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  h1 {
    font-size: 26px;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin-top: 1px;
    font-size: 14px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    header {
      min-height: 48px;
      padding-block: calc(var(--inset-top) + 2px) 2px;
    }
    .text {
      display: flex;
      align-items: baseline;
      gap: 12px;
    }
    h1 {
      font-size: 22px;
    }
  }
</style>
