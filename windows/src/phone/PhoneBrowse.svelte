<script lang="ts">
  import { untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { plural, t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { categoryLabel } from '../lib/lineup';
  import { store } from '../lib/store.svelte';
  import { about, ALL, MINE, TitleList, type TitleItem as Title } from '../lib/titleList.svelte';
  import RatingControls from '../lib/RatingControls.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { locked } from '../lib/widevine.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhonePoster from './PhonePoster.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { phone } from './state.svelte';

  /** The films or the series: genres on a line, posters three across, more on a wide screen. Only the rows in view are built. */
  let { kind }: { kind: 'movies' | 'series' } = $props();

  const GAP = 10;

  const titles = new TitleList(() => kind);
  $effect(() => titles.watch());
  let width = $state(0);

  const chips = $derived([
    { id: ALL, label: t('All') },
    ...(titles.mine.length ? [{ id: MINE, label: t('My list'), glyph: '', tint: 'var(--accent)' }] : []),
    ...titles.groups.map(([g]) => ({ id: `cat:${g}`, label: categoryLabel(g) })),
  ]);
  const shown = $derived(titles.shown);
  const short = new MediaQuery('(orientation: landscape) and (max-height: 560px)');
  const columns = $derived(short.current ? Math.ceil((width - 32 + GAP) / (100 + GAP)) : Math.max(3, Math.floor((width - 32 + GAP) / (150 + GAP))));
  const card = $derived(Math.max(60, Math.floor((width - 32 - GAP * (columns - 1)) / columns)));
  /** The poster (2:3), two lines of title, then the gap to the next row. */
  const rowHeight = $derived(Math.round(card * 1.5) + 7 + 40 + 14);
  const rows = $derived(Array.from({ length: Math.ceil(shown.length / columns) }, (_, r) => ({ r, cells: shown.slice(r * columns, (r + 1) * columns) })));

  $effect(() => {
    if (!chips.some((c) => c.id === titles.category)) titles.category = ALL;
  });

  function open(i: Title) {
    if ('movie' in i) phone.open({ kind: 'movie', item: i });
    else phone.open({ kind: 'series', item: i });
  }

  function hold(i: Title) {
    const saved = library.myList.has(i.id);
    phone.sheet = {
      title: about(i).name,
      entries: [
        'movie' in i
          ? { label: library.startAt(i.id) > 0 ? t('Resume') : t('Play'), icon: '', action: () => void store.playMovie(i) }
          : { label: t('Episodes'), icon: '', action: () => open(i) },
        { label: saved ? t('Remove from my list') : t('Add to my list'), icon: saved ? '' : '', action: () => library.toggleHidden(library.myList, i.id) },
      ],
    };
  }

  function status(i: Title) {
    const p = 'movie' in i ? library.progress[i.id] : undefined;
    return { progress: p && !p.watched && p.duration ? p.position / p.duration : 0, watched: !!p?.watched };
  }
</script>

<PhoneTopBar
  title={kind === 'movies' ? t('Movies') : t('Series')}
  detail={titles.total ? plural(titles.count, '{n} title', '{n} titles') : store.filling ? t('Loading…') : undefined}
/>

{#if !titles.total}
  <p class="ph-note">
    {store.filling
      ? t('Loading your sources…')
      : kind === 'movies'
        ? t('No movies. M3U playlists don’t carry any; add an Xtream account.')
        : t('No series. Add an Xtream account that has some.')}
  </p>
{:else}
  <div class="narrow">
  <PhoneChips label={t('Categories')} entries={chips} selected={titles.category} onpick={(id) => (titles.category = id)} />
  <RatingControls bind:order={titles.order} bind:minimum={titles.minimum} bind:picks={titles.picks} options={titles.options} items={titles.selected} info={about} choose={(_, title, entries) => (phone.sheet = { title, entries })} />
  </div>
  <div class="grid" bind:clientWidth={width}>
    {#if !shown.length}
      <p class="ph-note">{titles.busy ? t('Loading…') : t('Nothing matches.')}</p>
    {:else if width}
      {#key titles.key}
        <VirtualList items={rows} {rowHeight} key={(row) => String(row.r)}>
          {#snippet row(line)}
            <div class="line" {@attach () => untrack(() => titles.near(line.r * columns))}>
              {#each line.cells as i (i.id)}
                {@const s = status(i)}
                <div class="cell" style:width="{card}px">
                  <PhonePoster
                    title={about(i).name}
                    media={about(i)}
                    url={about(i).poster}
                    progress={s.progress}
                    watched={s.watched}
                    saved={library.myList.has(i.id)}
                    dimmed={'movie' in i && locked(i.movie)}
                    onclick={() => open(i)}
                    onhold={() => hold(i)}
                  />
                </div>
              {/each}
            </div>
          {/snippet}
        </VirtualList>
      {/key}
    {/if}
  </div>
{/if}

<style>
  .grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .line {
    display: flex;
    gap: 10px;
    padding: 0 var(--gutter);
  }
  .cell {
    flex: none;
  }
  .narrow {
    flex: none;
    display: flex;
    flex-direction: column;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    .narrow {
      flex-direction: row;
      align-items: flex-start;
    }
    .narrow :global(.chips) {
      flex: 1;
      min-width: 0;
    }
    .narrow :global(.filters) {
      flex: 1;
      min-width: 0;
      padding-top: 2px;
    }
  }
</style>
