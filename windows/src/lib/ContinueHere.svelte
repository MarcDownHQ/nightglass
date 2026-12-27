<script lang="ts">
  let { skip = 0 }: { skip?: number } = $props();
  import { t } from './i18n.svelte';
  import { nearby, deviceName } from './nearby.svelte';
  import { clock } from './theme';
</script>

{#if nearby.idle}
  {#each nearby.offers.slice(skip) as s (s.peer.id)}
    <button class="handoff" onclick={() => nearby.ask(s)}>
      <span aria-hidden="true" class="icon">&#xE768;</span>
      <span>{t('Continue from {name}', { name: deviceName(s.peer) })}<b>{s.offer.name}</b></span>
      <span class="mono">{s.offer.kind === 'live' ? t('Live') : clock(s.offer.position)}</span>
    </button>
  {/each}
{/if}

<style>
  .handoff {
    width: 100%;
    display: flex;
    align-items: center;
    text-align: left;
    gap: 14px;
    background: var(--accent-wash);
    color: var(--accent);
    border-radius: 14px;
    padding: 15px 20px;
    margin: 6px 0 14px;
  }
  .handoff b {
    display: block;
    color: var(--text);
    font-size: 1.25em;
    overflow-wrap: anywhere;
  }
  .handoff .mono {
    margin-left: auto;
  }
  .handoff:focus-visible,
  .handoff:focus-visible b {
    background: var(--lit);
    color: var(--lit-ink);
  }
</style>
