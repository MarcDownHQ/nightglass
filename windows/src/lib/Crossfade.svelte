<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { fade } from 'svelte/transition';

  let { src, onfail }: { src: string | null; onfail?: (src: string) => void } = $props();

  let shown = $state<string | null>(null);
  const duration = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 180;

  $effect(() => {
    const next = src;
    if (!next) {
      shown = null;
      return;
    }
    let live = true;
    const late = setTimeout(() => (shown = null), 400);
    const image = new Image();
    image.referrerPolicy = 'no-referrer';
    image.src = artwork.src(next);
    image.decode().then(
      () => live && (clearTimeout(late), (shown = next)),
      () => live && (clearTimeout(late), (shown = null), onfail?.(next)),
    );
    return () => {
      live = false;
      clearTimeout(late);
    };
  });
</script>

{#key shown}
  {#if shown}<img src={artwork.src(shown)} alt="" referrerpolicy="no-referrer" transition:fade={{ duration }} />{/if}
{/key}

<style>
  img {
    position: absolute;
    inset: 0;
  }
</style>
