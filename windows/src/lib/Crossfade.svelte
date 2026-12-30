<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { fade } from 'svelte/transition';

  let { src }: { src: string | null } = $props();

  let shown = $state<string | null>(null);
  const duration = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 180;

  // Derived: the effect must not run again for each other picture that fails.
  const wanted = $derived(artwork.shows(src) ? src : null);

  $effect(() => {
    const next = wanted;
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
      () => live && artwork.fail(next),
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
