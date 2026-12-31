<script lang="ts">
  import ChannelLogo from './ChannelLogo.svelte';
  import { device } from './device.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';
  import { dial } from './nav.svelte';
  import { store } from './store.svelte';

  const choice = $derived(dial.choice);
  const items = $derived(choice ? store.numberMatches(choice.number) : []);

  // The TV shell already moves focus with the remote.
  function move(e: KeyboardEvent) {
    if (!choice || device.form === 'tv' || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    if (!(e.target instanceof HTMLElement)) return;
    const target = e.target;
    const next = e.key === 'ArrowUp' ? target.previousElementSibling : target.nextElementSibling;
    if (target.closest('.matches') && next instanceof HTMLButtonElement) next.focus();
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={move} />

{#if choice}
  <Modal title={t('Channel {n}', { n: String(choice.number) })} close={() => dial.cancel()} width={410}>
    <div class="matches">
      {#each items as item (item.id)}
        <button onclick={() => {
          const pick = choice;
          dial.cancel();
          pick?.tune(item);
        }}>
          <ChannelLogo channel={item.channel} size={40} />
          <span>
            <b>{item.channel.name}</b>
            <small>{item.source.name}</small>
          </span>
          <span aria-hidden="true" class="icon">&#xE768;</span>
        </button>
      {:else}
        <p>{t('Channel {n} unavailable · {source}', { n: String(choice.number), source: store.sourceLabel })}</p>
      {/each}
    </div>
  </Modal>
{/if}

<style>
  .matches {
    display: grid;
    gap: 6px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    padding: 10px 14px;
    text-align: left;
    border-radius: var(--r-m);
    background: var(--surface);
  }
  button:hover { background: var(--raised); }
  button:focus {
    background: var(--lit);
    color: var(--lit-ink);
    --accent: #2a45b0;
    outline: none;
  }
  span:first-of-type {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  b { font-size: 17px; }
  small {
    display: block;
    margin-top: 2px;
    font-size: 15px;
    color: var(--accent);
  }
  .icon { font-size: 16px; }
</style>
