<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { categoryLabel } from '../lib/lineup';
  import { library } from '../lib/library.svelte';
  import type { SideEntry } from '../lib/liveTabs.svelte';
  import { store } from '../lib/store.svelte';
  import { about, MINE, type TitleItem } from '../lib/titleList.svelte';
  import { CONTINUE, LIMIT, type TitleRows } from '../lib/titleRows.svelte';
  import { locked } from '../lib/widevine.svelte';
  import { tv, type TvPage } from './state.svelte';
  import TvPosterCard from './TvPosterCard.svelte';
  import TvRows from './TvRows.svelte';

  /** Films or series as rows of posters, and above them the one the focus is on. */
  let { kind, feed, onall, ongrid }: { kind: 'movies' | 'series'; feed: TitleRows; onall: (id: string) => void; ongrid: () => void } = $props();

  $effect(() => feed.watch());

  const page = (x: TitleItem): TvPage => ('movie' in x ? { kind: 'movie', item: x } : { kind: 'series', item: x });

  let left = $state('');
  let at = $state(0);
  let focused = $state('');
  /** One that went away gives its place to the first. */
  const row = $derived(feed.rows.find((r) => r.id === left) ?? feed.rows[0]);
  const shown = $derived.by(() => {
    const items = row ? feed.items(row.id) : [];
    return items.find((x) => x.id === focused) ?? items[at] ?? items[0];
  });

  const stage = $derived(
    shown && {
      kind: 'title' as const,
      item: shown,
      name: about(shown).name,
      line: [about(shown).year, about(shown).group && categoryLabel(about(shown).group!)].filter(Boolean).join(' · '),
      plot: about(shown).plot,
      art: about(shown).poster,
      media: about(shown),
    },
  );

  let view: ReturnType<typeof TvRows>;

  export const focusAll = (id: string) => view.focusCard(id, '.all');

  /** Titles that come later keep the place of their card, which can have the focus. The others follow the title. */
  const key = (r: SideEntry, x: TitleItem | undefined, i: number) => (x && (r.id === CONTINUE || r.id === MINE) ? x.id : i);
  function progress(x: TitleItem) {
    const p = 'movie' in x ? library.progress[x.id] : undefined;
    return p && !p.watched && p.duration > 0 ? p.position / p.duration : 0;
  }
</script>

<TvRows
  bind:this={view}
  title={kind === 'movies' ? t('Movies') : t('Series')}
  stage={stage ?? null}
  rows={feed.rows}
  {row}
  limit={LIMIT}
  height={168}
  scope={kind}
  other={{ label: t('Show as a grid'), glyph: '\uF0E2' }}
  empty={feed.ready || !store.titleGroups[kind].length ? t('Nothing here yet.') : ''}
  {cards}
  onrow={(id) => (left = id)}
  onother={ongrid}
  {onall}
/>

{#snippet cards(r: SideEntry)}
  {@const items = feed.items(r.id)}
  <span hidden {@attach () => { void store.titleGroups; void feed.ready; untrack(() => void feed.load(r.id)); }}></span>
  {#each Array.from({ length: items.length || Math.min(LIMIT, r.count) }, (_, i) => items[i]) as x, i (key(r, x, i))}
    {@const started = r.id === CONTINUE && x ? feed.started.get(x.id) : undefined}
    <div class="cell">
      <TvPosterCard
        bare
        title={x ? about(x).name : ''}
        media={x && about(x)}
        url={x ? about(x).poster : null}
        saved={!!x && library.myList.has(x.id)}
        progress={started?.progress ?? (x ? progress(x) : 0)}
        watched={!!x && 'movie' in x && !!library.progress[x.id]?.watched}
        dimmed={!!x && 'movie' in x && locked(x.movie)}
        onfocus={() => { at = i; focused = x?.id ?? ''; }}
        onclick={() => { if (started) started.play(); else if (x) tv.page = page(x); }}
        oncontextmenu={(e) => x && tv.titleMenu(e, page(x))}
      />
    </div>
  {/each}
{/snippet}

<style>
  /* 2:3, as high as the row. */
  .cell {
    flex: 0 0 112px;
  }
</style>
