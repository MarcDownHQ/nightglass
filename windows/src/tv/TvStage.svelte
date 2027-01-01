<script module lang="ts">
import type { LiveItem } from '../lib/models';
import type { Title } from '../lib/onlineTitles';
import type { TitleItem } from '../lib/titleList.svelte';

export type Stage =
  | { kind: 'channel'; item: LiveItem }
  | { kind: 'title'; item?: TitleItem; station?: LiveItem; name: string; line: string; plot: string | null; art: string | null; media?: Title };
</script>

<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { artwork } from '../lib/artwork.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import Crossfade from '../lib/Crossfade.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { Info } from '../lib/models';
  import { ratings } from '../lib/ratings.svelte';
  import { store } from '../lib/store.svelte';
  import { decimal, displayName, hm, progress } from '../lib/theme';
  import { metaParts } from '../lib/titleInfo';

  /** Above the rows of a screen: what the focus is on, in full. */
  let { stage, children }: { stage: Stage | null; children?: Snippet } = $props();

  /** The provider is asked about a title once the focus rests on it, not for each one it passes. */
  const REST = 600;
  const title = $derived(stage?.kind === 'title' ? stage.item : undefined);
  const id = $derived(title?.id);
  let details = $state.raw<{ id: string; info: Info } | null>(null);
  $effect(() => {
    if (!id) return;
    const timer = setTimeout(() => untrack(() => {
      if (!title) return;
      ('movie' in title ? store.movieInfo(title) : store.seriesInfo(title))
        .then((info) => (details = { id, info }))
        .catch((e) => console.warn(`title info: ${e}`));
    }), REST);
    return () => clearTimeout(timer);
  });
  const info = $derived(id && details?.id === id ? details.info : null);
  const plot = $derived(stage?.kind === 'title' ? (info?.plot ?? stage.plot) : null);

  const featured = $derived(stage?.kind === 'channel' ? stage.item : undefined);
  const np = $derived(featured ? store.nowNext(featured.channel) : {});
  const picture = $derived((featured ? np.now?.artwork : stage?.kind === 'title' ? (info?.backdrop ?? stage.art) : null) ?? null);
  const art = $derived(artwork.shows(picture) ? picture : null);
</script>

<header class="stage">
  {#if featured}
    {@const item = featured}
    <div class="about">
      <p class="line">
        <ChannelLogo channel={item.channel} size={30} />
        {#if item.channel.number !== null}<span class="mono faint">{item.channel.number}</span>{/if}
        {#if np.now}<span>{displayName(item.channel.name)}</span>{/if}
        {#if store.sources.length > 1}<span class="source">{item.source.name}</span>{/if}
        {#if np.now}
          <span class="mono when">{hm(np.now.start)} – {hm(np.now.end)}</span>
          <span class="tv-progress"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
        {/if}
      </p>
      <h1 class="display">{np.now?.title ?? displayName(item.channel.name)}</h1>
      {#if np.now}
        {#if np.now.desc}<p class="plot" class:short={np.next}>{np.now.desc}</p>{/if}
      {:else}
        <p class="plot">{t('No program information')}</p>
      {/if}
      {#if np.next}<p class="next"><span class="mono">{hm(np.next.start)}</span> {np.next.title}</p>{/if}
    </div>
    {#if !art}<div class="brand"><ChannelLogo channel={item.channel} size={84}/></div>{/if}
  {:else if stage?.kind === 'title'}
    {@const rating = stage.media && ratings.value(stage.media)}
    <div class="about">
      <p class="line">
        {#if rating}<span class="mono rating"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
        <span>{metaParts(info).join(' · ') || stage.line}</span>
      </p>
      <h1 class="display">{stage.name}</h1>
      {#if plot}<p class="plot">{plot}</p>{/if}
    </div>
    {#if !art && stage.station}<div class="brand"><ChannelLogo channel={stage.station.channel} size={84} /></div>{/if}
  {:else}
    <div class="about">{@render children?.()}</div>
  {/if}
  {#if art}<div class="art"><Crossfade src={art} /></div>{/if}
  <span class="clock mono">{hm(store.now)}</span>
</header>

<style>
  /* As low as it goes: the rows are what the viewer came for. The picture goes on behind them. */
  .stage {
    position: relative;
    flex: none;
    height: 154px;
    box-sizing: border-box;
    padding: var(--safe-y) var(--safe-x) 0 14px;
  }
  .about {
    position: relative;
    z-index: 1;
    max-width: min(580px, 63%);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    min-height: 30px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  .line > span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .faint {
    color: var(--faint);
  }
  .source {
    font-weight: 500;
    color: var(--muted);
  }
  .rating {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--fav);
  }
  .rating .icon {
    font-size: 13px;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .line > .when {
    flex: none;
    font-weight: 500;
    color: var(--muted);
  }
  .line > .tv-progress {
    flex: 0 0 90px;
  }
  .plot {
    margin: 0;
    font-size: 14px;
    line-height: 1.45;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  /* A line for what is next. */
  .plot.short {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }
  .next {
    margin: 0;
    font-size: 13px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .brand {
    position: absolute;
    inset: 0 0 0 46%;
    display: grid;
    place-items: center;
    padding-left: 9%;
    background: radial-gradient(ellipse at 60% 48%, #253455, transparent 68%);
  }
  .art {
    position: absolute;
    inset: 0 0 auto auto;
    width: 60%;
    height: 280px;
  }
  .art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 22%;
    opacity: 0.8;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(to right, var(--bg), rgb(9 11 16 / 0.86) 24%, rgb(9 11 16 / 0.5) 46%, transparent 78%), linear-gradient(to top, var(--bg) 4%, transparent 75%);
  }
  .clock {
    position: absolute;
    top: var(--safe-y);
    right: var(--safe-x);
    z-index: 1;
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
    text-shadow: 0 1px 8px rgb(0 0 0 / 0.8);
  }
</style>
