<script lang="ts">
  import type { Title } from './onlineTitles';
  import { ratings } from './ratings.svelte';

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

<span class="badge mono" bind:this={anchor}>
  {#if rating}
    {#if ratings.get(title)?.rating}IMDb{:else}<span class="icon">&#xE735;</span>{/if}
    {rating.toFixed(1)}
  {/if}
</span>

<style>
  .badge {
    position: absolute;
    bottom: 8px;
    left: 7px;
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 1px;
    min-height: 1px;
    font-weight: 650;
    font-size: 12px;
    color: var(--text);
    background: rgb(9 11 16 / 0.88);
    border-radius: 5px;
  }
  .badge:not(:empty) {
    padding: 3px 6px;
  }
  .icon {
    color: var(--fav);
    font-size: 10px;
  }
</style>
