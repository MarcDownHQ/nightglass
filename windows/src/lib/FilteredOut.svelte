<script lang="ts">
  import { t } from './i18n.svelte';
  import { store } from './store.svelte';

  let { note, button }: { note: string; button: string } = $props();
</script>

<div>
  <p class={note}>{t('Nothing to show: the small catalog only keeps known platforms and sports, in English, French and Spanish.')}</p>
  <button class={button} onclick={() => store.setReduced(false)}>{t('Show the whole catalog')}</button>
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 48px 32px;
    text-align: center;
  }
  p {
    max-width: 460px;
    margin: 0 !important;
    padding: 0 !important;
    line-height: 1.45;
    color: var(--muted);
  }
  :global(.form-tv) div {
    align-items: flex-start;
    padding: 40px 14px;
    text-align: left;
  }
</style>
