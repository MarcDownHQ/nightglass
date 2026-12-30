<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { fades } from './fades';
  import { t } from './i18n.svelte';
  import { onDestroy, untrack } from 'svelte';
  import { fade } from 'svelte/transition';
  import ChannelLogo from './ChannelLogo.svelte';
  import { dialogFocus, onTop } from './dialogs.svelte';
  import { nav } from './nav.svelte';
  import { multiview } from './tilesState.svelte';
  import { player } from './player.svelte';
  import { rateHit, Searcher, type Hit, type Kind } from './searcher.svelte';
  import { store } from './store.svelte';
  import Tag from './Tag.svelte';

  /** Ctrl+K: one field across channels, guide programmes, movies and series. */
  const COLORS: Record<Kind | 'More', string> = {
    Live: 'var(--magenta)',
    TV: 'var(--cyan)',
    Movie: 'var(--cyan)',
    Series: 'var(--acid)',
    More: 'var(--dim)',
  };

  const search = new Searcher();
  let index = $state(0);
  $effect(() => player.reserve());

  let palette: HTMLElement;
  let input: HTMLInputElement;
  /** Something was opened from here: the focus does not go back to where it was before. */
  let left = false;
  let listEl: HTMLElement | undefined = $state();
  const hits = $derived(search.hits);
  const keyOf = (hit: Hit | undefined) => hit && hit.kind + hit.key;
  let chosen: string | undefined;

  function select(i: number) {
    index = i;
    chosen = keyOf(hits[i]);
  }

  // The list changes with the clock: the selection stays on its row, or in its place once that is gone.
  $effect.pre(() => {
    const at = hits.findIndex((hit) => keyOf(hit) === chosen);
    untrack(() => (index = at < 0 ? Math.max(0, Math.min(index, hits.length - 1)) : at));
  });

  $effect(() => search.watch());
  onDestroy(() => {
    search.forget();
    search.close();
  });

  $effect(() => {
    void search.query;
    index = 0;
    chosen = undefined;
  });

  $effect(() => {
    listEl?.children[index]?.scrollIntoView({ block: 'nearest' });
  });

  $effect(() => input.focus());

  function watch(item: Extract<Hit, { kind: 'Live' }>['item']) {
    if (multiview.open) {
      multiview.pick(item);
      return;
    }
    void player.collapse();
    nav.focusChannel = item.id;
    nav.section = 'live';
  }

  async function open(hit: Hit) {
    search.forget();
    if (hit.kind === 'More') return search.expand(hit.of);
    const { now } = store;
    const ended = hit.kind === 'TV' && hit.programme.end <= now;
    if (ended && !store.canReplay(hit.item, hit.programme, now)) return;
    left = true;
    nav.searching = false;
    if (multiview.open && (hit.kind === 'Movie' || hit.kind === 'Series' || ended)) {
      // A film or replay uses the main player, so bring its window back before playback.
      await multiview.close('replace');
    }
    switch (hit.kind) {
      case 'Live':
        watch(hit.item);
        break;
      case 'TV':
        if (search.programme(hit.item, hit.programme, now)) watch(hit.item);
        break;
      case 'Movie':
        void store.playMovie(hit.item);
        break;
      case 'Series':
        void player.collapse();
        nav.openSeries = hit.item;
        nav.section = 'series';
        break;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (!onTop(e, palette) || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'Escape') nav.searching = false;
    else if (e.key === 'Enter' && e.target instanceof HTMLButtonElement) return;
    else if (e.key === 'ArrowDown') select(Math.min(index + 1, Math.max(hits.length - 1, 0)));
    else if (e.key === 'ArrowUp') select(Math.max(index - 1, 0));
    else if (e.key === 'Enter') search.enter(() => nav.searching && hits[index] && void open(hits[index]));
    else return;
    if (e.key !== 'Escape') input.focus();
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

<div class="scrim" in:fade={{ duration: 150 }} onmousedown={(e) => e.target === e.currentTarget && (nav.searching = false)} role="presentation">
  <div class="palette" role="dialog" aria-label={t('Search')} bind:this={palette} use:dialogFocus={() => !left}>
    <label class="field">
      <span aria-hidden="true" class="icon">&#xE721;</span>
      <input bind:this={input} bind:value={search.query} placeholder={t('Channels, programs, movies, series')} spellcheck="false" />
      {#if search.busy}<span class="spinner" role="status" aria-label={t('Searching…')}></span>{/if}
    </label>
    {#if hits.length}
      <ul bind:this={listEl} role="listbox" use:fades>
        {#each hits as hit, i (keyOf(hit))}
          <li role="option" aria-selected={i === index}>
            <button class:on={i === index} {@attach rateHit(hit)} class:more={hit.kind === 'More'} onclick={() => open(hit)} onfocus={() => select(i)} onmousemove={() => select(i)}>
              <span class="kind" hidden={hit.kind === 'More'}>{#if hit.kind !== 'More'}<Tag text={hit.kind === 'Live' ? t('Live') : hit.kind === 'Movie' ? t('Movie') : hit.kind === 'Series' ? t('Series') : t('TV')} color={COLORS[hit.kind]} />{/if}</span>
              {#if hit.kind === 'Live' || hit.kind === 'TV'}
                <ChannelLogo channel={hit.item.channel} size={40} />
              {:else if hit.kind !== 'More'}
                {@const poster = hit.kind === 'Movie' ? hit.item.movie.poster : hit.item.series.poster}
                <span class="art">{#if poster}<img src={artwork.src(poster)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)} />{/if}</span>
              {/if}
              <span class="text">
                <span class="title">{hit.title}</span>
                {#if hit.sub}<small>{hit.sub}</small>{/if}
              </span>
              {#if hit.badge}<Tag text={hit.badge} color="var(--soft)" />{/if}
              {#if hit.detail}<span class="detail mono">{hit.detail}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {:else if search.query.trim() && search.results && !search.busy}
      <p class="none">{t('Nothing matches.')}</p>
    {/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: min(120px, 12vh) 0 16px;
    background: rgb(10 12 17 / 0.6);
  }
  .palette {
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    max-height: 100%;
    width: 760px;
    max-width: calc(100% - 32px);
    background: var(--ink);
    border: 1px solid rgb(233 236 242 / 0.1);
    border-radius: 14px;
    overflow: hidden;
  }
  .field {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 18px;
  }
  .field .icon {
    color: var(--cyan);
    font-size: 18px;
  }
  input {
    flex: 1;
    min-width: 0;
    font: inherit;
    font-size: 20px;
    font-weight: 600;
    color: var(--text);
    background: none;
    border: 0;
    outline: none;
  }
  input::placeholder {
    color: var(--dim);
  }
  .spinner {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid rgb(255 255 255 / 0.15);
    border-top-color: var(--accent);
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  ul {
    margin: 0;
    list-style: none;
    max-height: min(520px, 60vh);
    padding: 6px 0;
    box-sizing: border-box;
    overflow-y: auto;
    scroll-padding: 6px 0;
    border-top: 1px solid rgb(233 236 242 / 0.06);
    scrollbar-width: thin;
  }
  li button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 18px;
    text-align: left;
  }
  li button:focus-visible {
    outline-offset: -2px;
  }
  li button.on {
    background: rgb(143 168 255 / 0.18);
  }
  .kind {
    flex: none;
    order: 2;
    width: 58px;
    text-align: right;
  }
  .art {
    position: relative;
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: var(--r-s);
    background: var(--raised);
    overflow: hidden;
  }
  .art img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .title {
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .detail {
    order: 1;
    flex: none;
    max-width: 30%;
    font-size: 12px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  li button.more .title {
    font-size: 14px;
    color: var(--cyan);
  }
  .none {
    margin: 0;
    padding: 14px 18px;
    border-top: 1px solid rgb(233 236 242 / 0.06);
    font-size: 15px;
    color: var(--dim);
  }
</style>
