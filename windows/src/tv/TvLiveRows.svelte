<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import type { LiveRow, LiveTabs } from '../lib/liveTabs.svelte';
  import type { LiveItem } from '../lib/models';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvRows from './TvRows.svelte';

  /** Live as rows: one for each list and category, and above them the channel the focus is on. */
  let { live, onall, onlist }: { live: LiveTabs; onall: (id: string) => void; onlist: () => void } = $props();

  const LIMIT = 20;

  let left = $state('');
  let focused = $state.raw<LiveItem | null>(null);
  /** One that went away gives its place to the first. */
  const row = $derived(live.rows.find((r) => r.id === left) ?? live.rows[0]);
  const shown = $derived((focused && live.byId.get(focused.id)) ?? row?.items[0]);

  let view: ReturnType<typeof TvRows>;

  export const focusAll = (id: string) => view.focusCard(id, '.all');

  /** Back to a channel, in the row it was opened from if it is still there. */
  export async function focusItem(id: string) {
    if (!row) return;
    for (const r of [row, ...live.rows]) {
      const item = r.items.slice(0, LIMIT).find((c) => live.isPlaying(c, id));
      if (item) return view.focusCard(r.id, `[data-row="${CSS.escape(item.id)}"]`);
    }
    await focusAll(row.id);
  }
</script>

<div class="live">
  <TvRows
    bind:this={view}
    title={t('Live')}
    stage={shown ? { kind: 'channel', item: shown } : null}
    rows={live.rows}
    {row}
    limit={LIMIT}
    height={144}
    scope="live"
    other={{ label: t('Show as a list'), glyph: '\uE8FD' }}
    empty={t('No channel in this list yet.')}
    {cards}
    onrow={(id) => (left = id)}
    onother={onlist}
    {onall}
  />
</div>

{#snippet cards(r: LiveRow)}
  {#each r.items.slice(0, LIMIT) as item (item.id)}
    <TvChannelCard {item} marks from={{ title: r.label, list: r.items }} onfocus={() => (focused = item)} />
  {/each}
{/snippet}

<style>
  .live {
    display: contents;
    /* As high as the picture of a channel. */
    --all-width: 130px;
    --all-height: 94px;
  }
</style>
