<script lang="ts">
  import { t } from './i18n.svelte';
  import Menu from './Menu.svelte';
  import { isCaption } from './subtitles';
  import { trackName, type Track } from './tracks';

  /** Off, then the subtitle tracks of `tracks`; hidden when there are none. */
  let { tracks, onpick }: { tracks: Track[]; onpick: (id: number | 'no') => void } = $props();

  const subs = $derived(tracks.filter((tr) => tr.type === 'sub'));
  const items = $derived([
    { id: 'no' as const, name: t('Off'), selected: !subs.some((tr) => tr.selected) },
    ...subs.map((tr) => ({ id: tr.id, name: isCaption(tr) ? t('Closed captions') : trackName(tr) || t('Track {n}', { n: tr.id }), selected: tr.selected })),
  ]);
</script>

{#if subs.length}
  <Menu label={t('Subtitles')} {items} {onpick} />
{/if}
