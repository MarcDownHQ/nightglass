<script lang="ts">
  import type { Title } from './onlineTitles';
  import { ratings } from './ratings.svelte';
  import { decimal } from './theme';

  let { title }: { title: Title } = $props();
  let anchor: HTMLElement;
  const rating = $derived(ratings.value(title));

  $effect(() => {
    const current = title;
    if (!ratings.enabled) return;
    let visible = false;
    const observer = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      if (visible) void ratings.load(current, () => visible);
    });
    observer.observe(anchor);
    return () => {
      visible = false;
      observer.disconnect();
    };
  });
</script>

<span class="badge mono" class:rated={!!rating} bind:this={anchor}>
  {#if rating}
    {#if ratings.get(title)?.rating}IMDb{:else}<span aria-hidden="true" class="icon">&#xE735;</span>{/if}
    {decimal(rating)}
  {/if}
</span>

<style>
  .badge {
    position: absolute;
    top: 8px;
    left: 8px;
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 1px;
    min-height: 1px;
    font-weight: 650;
    font-size: 12px;
    color: var(--text);
  }
  .rated {
    padding: 3px 6px;
    border-radius: 6px;
    background: rgb(9 11 16 / 0.88);
  }
  .icon {
    color: var(--fav);
    font-size: 10px;
  }
</style>
