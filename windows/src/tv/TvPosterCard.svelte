<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import RatingBadge from '../lib/RatingBadge.svelte';
  import type { Title } from '../lib/onlineTitles';
  /** A film or a series as a poster; `wide` for what is carried on with, its progress under the picture. */
  const TONES = ['#3a2b3f', '#24403c', '#2b354f', '#4a3428', '#33303f', '#2a3f4a', '#40302f', '#283a2e'];

  let {
    title,
    url,
    media,
    subtitle,
    progress = 0,
    wide = false,
    saved = false,
    watched = false,
    dimmed = false,
    bare = false,
    onclick,
    onfocus,
    oncontextmenu,
  }: {
    title: string;
    url: string | null;
    media?: Title;
    subtitle?: string;
    /** Share already watched, 0…1. */
    progress?: number;
    wide?: boolean;
    saved?: boolean;
    watched?: boolean;
    /** Protected, while protected content is off. */
    dimmed?: boolean;
    /** Without its title below: the screen says it elsewhere. */
    bare?: boolean;
    onclick: () => void;
    onfocus?: () => void;
    oncontextmenu?: (e: MouseEvent) => void;
  } = $props();

  const tone = $derived(TONES[[...title].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % TONES.length]);
</script>

<button class="tv-card card" class:wide class:dimmed aria-label={bare ? title : undefined} {onclick} {onfocus} {oncontextmenu}>
  <span class="art" style:background={artwork.shows(url) ? null : tone}>
    {#if artwork.shows(url)}
      {#if wide}<img class="wash" src={artwork.src(url)} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" />{/if}
      <img src={artwork.src(url)} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={() => artwork.fail(url)} />
    {:else}
      <span class="fallback">{title}</span>
    {/if}
    {#if media}<RatingBadge title={media} />{/if}
    {#if watched}<span aria-hidden="true" class="mark icon">&#xE73E;</span>{:else if saved}<span aria-hidden="true" class="mark icon">&#xEB52;</span>{/if}
    {#if progress > 0}<span class="tv-progress"><span style:width="{progress * 100}%"></span></span>{/if}
  </span>
  {#if !bare}<b>{title}</b>{/if}
  {#if subtitle !== undefined}<small>{subtitle}</small>{/if}
</button>

<style>
  .card {
    width: 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 3px;
    text-align: left;
  }
  .card.wide {
    flex: none;
    width: 168px;
  }
  .art {
    position: relative;
    display: block;
    aspect-ratio: 2 / 3;
    margin-bottom: 6px;
    border-radius: var(--r-m);
    background: var(--surface);
    overflow: hidden;
  }
  .art:last-child { margin-bottom: 0; }
  .wide .art {
    aspect-ratio: 16 / 9;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .wide img {
    position: absolute;
    inset: 0;
    object-fit: contain;
  }
  .wide .wash {
    object-fit: cover;
    filter: blur(12px) brightness(0.55) saturate(1.2);
    transform: scale(1.2);
  }
  .dimmed img {
    opacity: 0.35;
  }
  .fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 10px;
    font-size: 13px;
    font-weight: 600;
    text-align: center;
    color: var(--soft);
  }
  .mark {
    position: absolute;
    top: 7px;
    right: 7px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: rgb(9 11 16 / 0.8);
    font-size: 12px;
    color: var(--accent);
  }
  .tv-progress {
    position: absolute;
    inset: auto 0 0;
    border-radius: 0;
    background: rgb(9 11 16 / 0.6);
  }
  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-size: 14px;
    font-weight: 600;
  }
  /* In the room between two rows. */
  .card:focus b:last-child {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    margin-bottom: -18px;
    white-space: normal;
    line-height: 17px;
  }
  small {
    min-height: 16px;
    font-size: 12px;
    color: var(--muted);
  }
  .card:not(:focus) b {
    color: var(--soft);
  }
</style>
