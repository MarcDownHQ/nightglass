<script lang="ts">
  import { artwork } from './artwork.svelte';
  import type { Channel } from './models';
  import { initials } from './theme';

  /** Muted tiles for channels without a logo; a name always gets the same one. */
  const TONES = ['#26324a', '#382b47', '#21403a', '#45362a', '#2c3a4a', '#3e2b33'];

  // `color` is kept for callers; the tile takes its tone from the name.
  let { channel, size = 42 }: { channel: Channel; color?: string; size?: number } = $props();
  const tone = $derived(TONES[[...channel.name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % TONES.length]);
</script>

<div class="logo" style:width="{size}px" style:height="{size}px" style:background={artwork.shows(channel.logo) ? null : tone} style:border-radius="{Math.round(size * 0.24)}px">
  {#if artwork.shows(channel.logo)}
    <img style:padding="{Math.max(2, Math.round(size * 0.12))}px" src={artwork.src(channel.logo)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => artwork.fail(channel.logo!)} />
  {:else}
    <span style:font-size="{Math.round(size * 0.3)}px">{initials(channel.name)}</span>
  {/if}
</div>

<style>
  .logo {
    flex: none;
    display: grid;
    /* Held to the tile: a tall logo would grow an automatic row and lose its foot. */
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    place-items: center;
    box-sizing: border-box;
    background: var(--raised);
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    box-sizing: border-box;
  }
  span {
    font-weight: 700;
    color: var(--text);
  }
</style>
