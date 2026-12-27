<script lang="ts">
  import { t } from './i18n.svelte';
  import Menu from './Menu.svelte';
  import { player } from './player.svelte';
  import SubtitleMenu from './SubtitleMenu.svelte';
  import { clock } from './theme';
  import { trackName } from './tracks';

  const chapters = $derived(player.chapters.map((c, i) => ({ id: i, name: `${clock(c.start)} · ${c.title}`, selected: i === player.chapter })));

  const video = $derived(player.qualityOptions);
  const audio = $derived(player.audioTracks.map((tr) => ({ id: tr.id, name: trackName(tr) || t('Track {n}', { n: tr.id }), selected: tr.selected })));
</script>

{#if !player.stopped}
  {#if chapters.length}
    <Menu label={t('Chapters')} items={chapters} onpick={(i) => player.seekTo(player.chapters[i].start)} />
  {/if}
  {#if video.length}
    <Menu label={t('Quality')} items={video} onpick={(id) => player.selectQuality(id)} />
  {/if}
  {#if audio.length > 1}
    <Menu label={t('Audio')} items={audio} onpick={(id) => player.selectTrack('audio', id)} />
  {/if}
  <SubtitleMenu tracks={player.tracks} onpick={(id) => player.selectTrack('sub', id)} />
{/if}
