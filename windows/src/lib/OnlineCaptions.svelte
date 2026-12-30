<script lang="ts">
  import { followCaptions, onlineSubs } from './onlineSubtitles.svelte';
  import { player } from './player.svelte';

  let text = $state('');
  $effect(() => {
    if (!onlineSubs.cues.length) {
      text = '';
      return;
    }
    const running = !player.paused && !player.buffering && !player.loading && !player.error;
    return followCaptions(onlineSubs.cues, player.time, running, line => text = line);
  });
</script>

{#if text && !player.loading && !player.error}
  <div class="captions"><span>{text}</span></div>
{/if}

<style>
  .captions {
    position: absolute;
    inset: 0;
    container-type: size;
    pointer-events: none;
    display: grid;
    align-items: end;
    justify-items: center;
    overflow: hidden;
  }
  span {
    margin-bottom: 5%;
    max-width: 90%;
    font-size: 4.7cqh;
    font-weight: 600;
    line-height: 1.24;
    text-align: center;
    white-space: pre-line;
    overflow-wrap: anywhere;
    color: white;
    /* The outline mpv draws: 1.65 for 720 of height on each side, half of the stroke being under the letters. */
    -webkit-text-stroke: 0.46cqh #000;
    paint-order: stroke fill;
  }
</style>
