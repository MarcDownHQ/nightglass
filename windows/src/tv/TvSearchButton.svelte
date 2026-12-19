<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { tv } from './state.svelte';

  let { scope }: { scope: 'live' | 'movies' | 'series' } = $props();
</script>

<button class="tv-row search" onclick={() => (tv.searching = scope)}>
  <span class="icon" aria-hidden="true">&#xE721;</span>
  {t('Search')}
</button>

<style>
  .search {
    flex: none;
    height: 42px;
    background: var(--raised);
    font-size: 16px;
    font-weight: 600;
  }
</style>
