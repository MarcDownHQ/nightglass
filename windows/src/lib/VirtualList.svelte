<script lang="ts" generics="T">
  import { untrack, type Snippet } from 'svelte';

  /** Renders only the rows in view: providers list tens of thousands of channels. */
  let {
    items,
    rowHeight,
    key,
    row,
    header,
    headerHeight = 0,
    remember,
    fade = 0,
    keep = -1,
    overscan = 6,
  }: {
    items: T[];
    rowHeight: number;
    key: (item: T) => string;
    row: Snippet<[T]>;
    /** Scrolls with the rows, above them. */
    header?: Snippet;
    headerHeight?: number;
    remember?: { offsets: Map<string,{top:number; selected?:string}>; key:string; selected?:string };
    fade?: number;
    /** The row to keep in view when the list gets shorter, unless it was scrolled away. */
    keep?: number;
    /** Rows kept ready past each edge. */
    overscan?: number;
  } = $props();

  let viewport: HTMLElement;
  let scrollTop = $state(0);
  let height = $state(0);
  const start = $derived(Math.max(0, Math.floor((scrollTop - headerHeight) / rowHeight) - overscan));
  const visible = $derived(items.slice(start, Math.ceil((scrollTop - headerHeight + height) / rowHeight) + overscan));

  const below = $derived(headerHeight + items.length * rowHeight - height - scrollTop);
  const edge = (more: number) => `${Math.min(fade, Math.max(0, more))}px`;

  // Its own observer rather than bind:clientHeight, which missed the first layout of a list mounted in a hidden or collapsing area.
  $effect(() => {
    const observer = new ResizeObserver(() => {
      const shorter = viewport.clientHeight < height;
      height = viewport.clientHeight;
      if (kept && shorter) reveal(keep);
    });
    observer.observe(viewport);
    height = viewport.clientHeight;
    return () => observer.disconnect();
  });

  /** The row to keep was in view as of the last scroll: once the list has another size, it is too late to tell. */
  let kept = false;
  function look() {
    const top = headerHeight + keep * rowHeight - viewport.scrollTop;
    kept = keep >= 0 && top > -rowHeight && top < viewport.clientHeight;
  }
  $effect(() => {
    void keep;
    untrack(look);
  });

  // Rows of another height: the same ones stay in view.
  let drawn = untrack(() => rowHeight);
  $effect(() => {
    if (rowHeight === drawn) return;
    const past = viewport.scrollTop - headerHeight;
    if (past > 0) viewport.scrollTop = headerHeight + (past * rowHeight) / drawn;
    drawn = rowHeight;
    scrollTop = viewport.scrollTop;
  });

  // The key changes by remounting the list. Keep the last few browsing positions.
  export function restore() {
    if (!remember) return false;
    const saved = remember.offsets.get(remember.key);
    if (!saved || saved.selected !== remember.selected) return false;
    viewport.scrollTop = saved.top;
    scrollTop = viewport.scrollTop;
    return true;
  }

  function scrolled() {
    if (!viewport) return;
    scrollTop = viewport.scrollTop;
    look();
    if (!remember) return;
    const {offsets,key}=remember;
    offsets.delete(key);
    if (offsets.size>=40) offsets.delete(offsets.keys().next().value!);
    offsets.set(key, {top:scrollTop, selected:remember.selected});
  }

  /** Moving the focus scrolls the list: the next key can come before the browser reports it, and needs the rows there. */
  function focused() {
    queueMicrotask(() => {
      if (viewport) scrolled();
    });
  }

  /** Scrolls just enough to show the row. */
  export function reveal(index: number) {
    if (index < 0) return;
    const height = viewport.clientHeight - parseFloat(getComputedStyle(viewport).paddingBottom);
    const top = headerHeight + index * rowHeight;
    if (height < rowHeight) viewport.scrollTop = top + (rowHeight - height) / 2;
    else if (top - fade < viewport.scrollTop) viewport.scrollTop = top - fade;
    else if (top + rowHeight + fade > viewport.scrollTop + height) viewport.scrollTop = top + rowHeight + fade - height;
    // Render the new slice for callers that focus the row on the next tick.
    scrollTop = viewport.scrollTop;
    look();
  }
</script>

<div class="viewport" class:fades={fade} style:--fade-top={edge(scrollTop)} style:--fade-bottom={edge(below)} style:scroll-padding-block={fade ? `${fade}px` : undefined} bind:this={viewport} onscroll={scrolled} onfocusin={focused}>
  <div class="content" style:height="{headerHeight + items.length * rowHeight}px">
    {#if header}<div class="header" style:height="{headerHeight}px">{@render header()}</div>{/if}
    {#each visible as item, i (key(item))}
      <div class="row" style:top="{headerHeight + (start + i) * rowHeight}px" style:height="{rowHeight}px">{@render row(item)}</div>
    {/each}
  </div>
</div>

<style>
  .viewport {
    flex: 1;
    min-height: 0;
    padding-bottom: var(--float-room, 0px);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: rgb(233 236 242 / 0.15) transparent;
  }
  .content {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
  }
</style>
