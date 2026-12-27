<script lang="ts">
  import OnlineCaptions from '../lib/OnlineCaptions.svelte';
  import { player } from '../lib/player.svelte';
  import { followVideo, videoHole } from '../lib/video.svelte';

  /**
   * The window onto the video, as large as its box allows at the picture's own shape. The bars beside a picture
   * narrower or wider than the box are painted here: under the page there is only the video, not a black screen.
   */
  let W = $state(0);
  let H = $state(0);
  const ratio = $derived(player.width > 0 && player.height > 0 ? player.width / player.height : 16 / 9);
  const w = $derived(Math.round(Math.min(W, H * ratio)));
  const h = $derived(Math.round(Math.min(H, W / ratio)));

  // Between other bars, the picture can move and keep its size.
  $effect(() => {
    void [W, H, w, h];
    followVideo();
  });
</script>

<div class="frame" bind:clientWidth={W} bind:clientHeight={H}>
  {#if W && H}
    <div class="bar" style:flex-basis="{(H - h) / 2}px"></div>
    <div class="row" style:height="{h}px">
      <div class="bar" style:flex-basis="{(W - w) / 2}px"></div>
      <div class="video" use:videoHole={0} style:width="{w}px"><OnlineCaptions /></div>
      <div class="bar" style:flex-basis="{(W - w) / 2}px"></div>
    </div>
    <div class="bar" style:flex-basis="{(H - h) / 2}px"></div>
  {/if}
</div>

<style>
  .frame {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .row {
    flex: none;
    display: flex;
  }
  .video {
    position: relative;
    flex: none;
  }
  .bar {
    flex: 1 0 0;
    background: #000;
  }
</style>
