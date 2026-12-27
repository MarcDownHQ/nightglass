<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { sync } from '../lib/sync.svelte';
  import { focusOn } from './focus';
  import { letters, matches } from './joinPad';

  let { manual, close }: { manual: (prefix: string) => void; close: () => void } = $props();

  let words = $state.raw<string[][]>([]);
  let parts = $state(['', '', '']);
  let step = $state(0);
  let prefix = $state('');
  const suggestions = $derived(matches(words[step - 1] ?? [], prefix));
  const labels = $derived([t('Number'), t('First word'), t('Second word')]);
  const code = $derived(parts.join('-'));
  let root: HTMLElement;
  let pad = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  let confirm = $state<HTMLButtonElement>();

  onMount(() => {
    void invoke<string[][]>('sync_words').then((r) => (words = r)).catch(() => {
      if (root?.isConnected) manual(parts.filter(Boolean).join('-'));
    });
    firstKey();
  });

  function firstKey() {
    focusOn(pad?.querySelector<HTMLButtonElement>('button:not(:disabled)'));
  }

  async function edit(index: number) {
    step = index;
    prefix = '';
    sync.joinError = null;
    await tick();
    if (step === 3) focusOn(confirm);
    else firstKey();
  }

  function type(key: string, remote = false) {
    if (sync.joining || step === 3) return;
    if (step === 0) {
      if (!/^[0-9]$/.test(key)) return;
      parts[0] = parts[0].length === 7 ? key : parts[0] + key;
      if (parts[0].length === 7) void edit(parts[1] ? (parts[2] ? 3 : 2) : 1);
    } else if (/^[2-9a-z]$/.test(key) && suggestions.length) {
      prefix += key;
      void tick().then(() => {
        if (list) list.scrollTop = 0;
        if (remote && suggestions.length <= 4) {
          if (!focusOn(list?.querySelector('button'))) firstKey();
        }
      });
    }
  }

  function erase() {
    if (step === 0) parts[0] = parts[0].slice(0, -1);
    else if (prefix) prefix = prefix.slice(0, -1);
    else void edit(step - 1);
  }

  function pick(word: string) {
    parts[step] = word;
    void edit(parts[2] ? 3 : 2);
  }

  function keydown(e: KeyboardEvent) {
    if (sync.joining || e.ctrlKey || e.altKey || e.metaKey || !root.contains(document.activeElement)) return;
    if (e.key === 'Backspace') { erase(); firstKey(); }
    else if (/^[0-9a-z]$/i.test(e.key)) type(e.key.toLowerCase(), true);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydowncapture={keydown} />

<div class="entry" bind:this={root}>
  <div class="parts" data-focus-group data-focus-wall="left right">
    {#each labels as label, i}
      <button class="tv-row part" aria-current={step === i ? 'true' : undefined}
        disabled={sync.joining || (i > 0 && (parts[0].length !== 7 || !parts[i - 1]))}
        onclick={() => edit(i)}>
        <small>{label}</small>
        <b class="mono">{i === step && i > 0 && prefix ? prefix : parts[i] || '…'}</b>
      </button>
    {/each}
  </div>
  {#if step < 3}
    <div class="body">
      <div class="pad" bind:this={pad} data-focus-group data-focus-nearest>
        {#each [1, 2, 3, 4, 5, 6, 7, 8, 9, 0] as n (n)}
          <button class="tv-key" class:zero={n === 0} disabled={step > 0 && n < 2} onclick={() => type(String(n))}>
            {n}{#if step}<small>{letters[n]}</small>{/if}
          </button>
        {/each}
        <button class="tv-key" aria-label={t('Erase')} onclick={erase}><span aria-hidden="true" class="icon">&#xE72B;</span></button>
      </div>
      <div class="options">
        {#if !step}
          <p>{t('Enter the seven digits of the host’s code.')}</p>
        {:else}
          <p>{t('Press one key per letter, then choose the word.')}</p>
          {#if !words.length}
            <p>{t('Loading…')}</p>
          {:else if !prefix}
            <p class="hint">{step === 1 ? t('For example, press 4 8 4 for “guitarist”.') : t('For example, press 7 3 8 for “revenge”.')}</p>
          {:else}
            <div class="words" bind:this={list} data-focus-group data-focus-nearest data-focus-wall="up down">
              {#each suggestions as word (word)}
                <button class="tv-row" onclick={() => pick(word)}>{word}</button>
              {:else}
                <p class="hint">{t('No match. Erase a digit and try again.')}</p>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
    </div>
  {:else}
    <p>{sync.joinError || t('Check the code, then press Join.')}</p>
  {/if}
  <div class="actions">
    {#if step < 3}
      <button class="tv-pill" onclick={() => manual(parts.filter(Boolean).join('-'))}>{t('Type the full code')}</button>
    {/if}
    <button class="tv-pill" onclick={close}>{t('Cancel')}</button>
    {#if step === 3}
      <button class="tv-pill" bind:this={confirm} aria-disabled={sync.joining} onclick={() => !sync.joining && sync.join(code)}>
        {sync.joining ? t('Connecting…') : t('Join')}
      </button>
    {/if}
  </div>
</div>

<style>
  .entry { display: grid; gap: 16px; }
  .parts, .pad { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .parts .part { padding: 8px 12px; align-items: flex-start; flex-direction: column; gap: 2px; background: var(--raised); }
  .part small, .hint { color: var(--muted); font-size: 14px; }
  .part b { font-size: 20px; }
  .part[aria-current] small { color: var(--accent); }
  .parts button:disabled { opacity: 0.6; }
  .body { display: grid; grid-template-columns: 280px 1fr; gap: 20px; }
  .pad { align-content: start; }
  .tv-key { height: 45px; font-size: 20px; font-weight: 650; border-radius: 9px; background: var(--raised); }
  .tv-key small { margin-left: 6px; color: var(--muted); font-size: 12px; text-transform: uppercase; }
  .zero { grid-column: 2; }
  .tv-key:disabled { opacity: 0.3; }
  .options { display: flex; flex-direction: column; gap: 10px; height: 198px; }
  p { margin: 0; color: var(--soft); font-size: 16px; line-height: 1.35; overflow-wrap: anywhere; }
  .words { overflow-y: auto; scrollbar-width: thin; }
  .words button { height: 36px; font-size: 17px; font-weight: 600; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; }
  .actions button[aria-disabled='true'] { opacity: 0.6; }
</style>
