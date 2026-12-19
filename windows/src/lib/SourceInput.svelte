<script lang="ts">
  import { device } from './device.svelte';
  import { t } from './i18n.svelte';
  import type { Field } from './models';

  let { field, value, change, editing = false, masked = field?.kind === 'secret', required = false, placeholder }: {
    field?: Field;
    value: string;
    change: (value: string) => void;
    editing?: boolean;
    masked?: boolean;
    required?: boolean;
    placeholder?: string;
  } = $props();

  const id = $props.id();
  const label = $derived(field ? t(field.label) : t('Name'));
  const password = $derived(field?.kind === 'secret');
  const phone = $derived(device.form === 'phone');
  let input: HTMLInputElement;
  let visible = $state(false);
  const reveal = $derived(visible
    ? (password ? t('Hide password') : t('Hide value'))
    : (password ? t('Show password') : t('Show value')));

  $effect(() => {
    if (!value) visible = false;
  });
</script>

<div class="field" class:editing class:touch={phone}>
  <label for={id}>
    {label}
    {#if phone && !editing && field && !field.required && !field.label.includes('optional')}<i>{t('optional')}</i>{/if}
  </label>
  <div class="entry" onfocusout={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) visible = false; }}>
    <input bind:this={input} {id} {value} {required} type={masked && !visible ? 'password' : 'text'}
      data-reveal={masked ? '' : undefined}
      placeholder={placeholder ?? field?.placeholder ?? (field || editing ? '' : t('My provider'))}
      oninput={e => change(e.currentTarget.value)}
      inputmode={field?.kind === 'url' || field?.kind === 'location' ? 'url' : undefined}
      autocomplete="off" autocapitalize={field ? 'off' : 'words'} spellcheck="false"
      enterkeyhint={phone && !field ? 'next' : undefined} />
    {#if device.form !== 'tv' && value}
      {#if masked}
        <button type="button" class="icon" aria-label={reveal} title={reveal} aria-controls={id}
          onmousedown={e => e.preventDefault()} onclick={() => { visible = !visible; input.focus(); }}>
          {visible ? '\uED1A' : '\uE7B3'}
        </button>
      {/if}
      <button type="button" class="icon" aria-label={t('Clear {field}', { field: label })} title={t('Clear')} aria-controls={id}
        onmousedown={e => e.preventDefault()} onclick={() => { change(''); input.focus(); }}>&#xE711;</button>
    {/if}
  </div>
</div>

<style>
  .field { display: grid; min-width: 0; gap: 5px; }
  label { overflow-wrap: anywhere; font-size: 13px; font-weight: 600; color: var(--dim); }
  .entry {
    display: flex;
    min-width: 0;
    border-radius: 8px;
    background: rgb(10 12 17 / 0.6);
    border: 1px solid var(--border);
  }
  .entry:focus-within { border-color: var(--cyan); }
  input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    border-radius: inherit;
    padding: 9px;
    color: var(--text);
    font-size: 13px;
    user-select: text;
  }
  input::placeholder { color: var(--faint); }
  button { width: 34px; font-size: 16px; border-radius: 6px; color: var(--muted); }
  button:hover, button:focus-visible { background: var(--hover); color: var(--text); }
  .editing label { font-size: 15px; font-weight: 400; }
  .editing .entry, .touch .entry { background: var(--raised); }
  .editing input, .touch input { padding: 10px 12px; font-size: 16px; }
  .touch button { width: 44px; min-height: 44px; }
  .touch:not(.editing) .entry { min-height: 50px; border-radius: var(--r-m); }
  .touch:not(.editing) label { font-size: 14px; font-weight: 500; color: var(--soft); }
  i { margin-left: 8px; font-style: normal; font-weight: 400; color: var(--faint); }
</style>
