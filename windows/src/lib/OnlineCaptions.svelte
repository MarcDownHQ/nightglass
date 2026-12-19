<script lang="ts">
  import { onlineSubs } from './onlineSubtitles.svelte';
  import { player } from './player.svelte';

  const text = $derived(onlineSubs.text(player.time));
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
    padding: 0.1em 0.35em;
    border-radius: 0.15em;
    font-size: 4.7cqh;
    font-weight: 600;
    line-height: 1.24;
    text-align: center;
    text-shadow: 0 1px 3px #000;
    white-space: pre-line;
    overflow-wrap: anywhere;
    color: white;
    background: rgb(0 0 0 / 0.65);
  }
</style>
