<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import RatingBadge from '../lib/RatingBadge.svelte';
  import type { Title } from '../lib/onlineTitles';
  import { longpress } from './press';

  /** A film's or a series' poster with its title under it. Without artwork, a muted tile carrying the title. */
  const TONES = ['#3a2b3f', '#24403c', '#2b354f', '#4a3428', '#33303f', '#2a3f4a', '#40302f', '#283a2e'];
  let {
    title,
    url,
    media,
    subtitle,
    progress = 0,
    watched = false,
    saved = false,
    dimmed = false,
    onclick,
    onhold,
  }: {
    title: string;
    url: string | null;
    media?: Title;
    subtitle?: string;
    /** Share already watched, 0 to 1. */
    progress?: number;
    watched?: boolean;
    saved?: boolean;
    /** Protected, while protected content is off. */
    dimmed?: boolean;
    onclick: () => void;
    onhold?: () => void;
  } = $props();

  const tone = $derived(TONES[[...title].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % TONES.length]);
</script>

<button class="poster" class:dimmed {onclick} use:longpress={onhold}>
  <span class="art" style:background={artwork.shows(url) ? null : tone}>
    {#if artwork.shows(url)}
      <img src={artwork.src(url)} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={() => artwork.fail(url)} />
    {:else}
      <span class="fallback">{title}</span>
    {/if}
    {#if media}<RatingBadge title={media} />{/if}
    {#if watched}<span aria-hidden="true" class="mark icon">&#xE73E;</span>{:else if saved}<span aria-hidden="true" class="mark saved icon">&#xEB52;</span>{/if}
    {#if progress > 0}<span class="bar"><span style:width="{Math.min(1, progress) * 100}%"></span></span>{/if}
  </span>
  <span class="title">{title}</span>
  {#if subtitle}<span class="sub">{subtitle}</span>{/if}
</button>

<style>
  .poster {
    width: 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    text-align: left;
  }
  .art {
    position: relative;
    width: 100%;
    aspect-ratio: 2 / 3;
    display: grid;
    place-items: center;
    border-radius: var(--r-s);
    background: var(--raised);
    overflow: hidden;
    transition:
      transform 0.14s,
      opacity 0.14s;
  }
  .poster:active .art {
    transform: scale(0.96);
    opacity: 0.8;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .fallback {
    padding: 10px;
    font-size: 13px;
    font-weight: 600;
    line-height: 1.25;
    text-align: center;
    color: rgb(255 255 255 / 0.85);
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .mark {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: rgb(9 11 16 / 0.78);
    font-size: 11px;
    color: var(--text);
  }
  .mark.saved {
    color: var(--accent);
  }
  .bar {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    background: rgb(9 11 16 / 0.6);
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .title {
    margin-top: 7px;
    font-size: 13px;
    font-weight: 500;
    line-height: 1.25;
    color: var(--soft);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .sub {
    margin-top: 2px;
    font-size: 12px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dimmed .art {
    opacity: 0.4;
  }
</style>
