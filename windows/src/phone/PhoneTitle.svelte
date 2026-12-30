<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import Crossfade from '../lib/Crossfade.svelte';
  import { decimal } from '../lib/theme';
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import PhonePage from './PhonePage.svelte';

  /** The top of a film's or a series' page: its artwork, its name, what the provider says of it; the rest under. */
  let {
    title,
    poster,
    backdrop,
    rating,
    meta,
    watched = false,
    children,
  }: {
    title: string;
    poster: string | null;
    backdrop: string | null;
    rating: number | null;
    meta: string[];
    watched?: boolean;
    children: Snippet;
  } = $props();

  let noBackdrop = $state(false);
  let noPoster = $state(false);
  const wide = $derived(backdrop && !noBackdrop ? backdrop : null);
</script>

<PhonePage {title} floating>
  <div class="banner">
    {#if poster && !noPoster}<img class="blurred" src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => (noPoster = true)} />{/if}
    <Crossfade src={wide} onfail={() => (noBackdrop = true)} />
  </div>
  <div class="head">
    {#if poster && !noPoster}
      <img class="cover" src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => (noPoster = true)} />
    {/if}
    <div class="names">
      <h1 class="display">{title}</h1>
      <p class="meta">
        {#if rating && rating > 0}<span class="mono score"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
        {#each meta as part (part)}<span>{part}</span>{/each}
        {#if watched}<span class="seen"><span aria-hidden="true" class="icon">&#xE73E;</span>{t('Watched')}</span>{/if}
      </p>
    </div>
  </div>
  <div class="rest">{@render children()}</div>
</PhonePage>

<style>
  .banner {
    position: relative;
    height: calc(var(--inset-top) + 200px);
    overflow: hidden;
    background: var(--surface);
  }
  .banner :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 25%;
  }
  .banner .blurred {
    filter: blur(28px) saturate(1.2);
    transform: scale(1.3);
    opacity: 0.7;
  }
  /* The artwork fades into the page, so the title under it stays readable whatever the picture. */
  .banner::after {
    content: '';
    position: absolute;
    inset: 40% 0 0;
    background: linear-gradient(to bottom, transparent, var(--bg));
  }
  /* Under a reminder, the page no longer starts at the edge of the screen. */
  :global(:root:has(.banners:not(.over))) .banner::before {
    content: '';
    position: absolute;
    z-index: 1;
    inset: 0 0 auto;
    height: 64px;
    background: linear-gradient(var(--bg), transparent);
  }
  .head {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 14px;
    margin-top: -72px;
    padding: 0 var(--gutter);
  }
  .cover {
    flex: none;
    width: 104px;
    aspect-ratio: 2 / 3;
    object-fit: cover;
    border-radius: var(--r-s);
    background: var(--raised);
    box-shadow: 0 10px 28px rgb(0 0 0 / 0.5);
  }
  .names {
    flex: 1;
    min-width: 0;
    padding-bottom: 2px;
  }
  h1 {
    font-size: 24px;
    line-height: 1.15;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    margin-top: 8px;
    font-size: 14px;
    color: var(--muted);
  }
  .meta .icon {
    margin-right: 5px;
    font-size: 11px;
  }
  .seen {
    color: var(--soft);
  }
  .rest {
    position: relative;
    padding: 20px 0 32px;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    .banner {
      height: calc(var(--inset-top) + 124px);
    }
    .head {
      margin-top: -60px;
    }
    .cover {
      width: 80px;
    }
    .rest {
      padding-top: 16px;
    }
  }
</style>
