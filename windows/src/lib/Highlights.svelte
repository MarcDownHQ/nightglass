<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import ChannelLogo from './ChannelLogo.svelte';
  import { device } from './device.svelte';
  import { playPrompt } from './playPrompt.svelte';
  import { toggleReminder } from './guideActions';
  import type { HomeFeed } from './homeFeed.svelte';
  import { t } from './i18n.svelte';
  import { MOBILE } from './platform';
  import { library } from './library.svelte';
  import type { LiveItem, Programme } from './models';
  import { programmeMenu } from './programmeMenu';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { displayName, hm } from './theme';

  let { feed, onfocus }: { feed: HomeFeed; onfocus?: (item: LiveItem, p: Programme) => void } = $props();
  let recordings = $state.raw<string[]>([]);
  $effect(() => {
    if (MOBILE || player.recording || store.locking) return;
    void invoke<string[]>('recordings')
      .then((files) => (recordings = files))
      .catch(() => {});
  });
  const title = (file: string) => file.split(/[\\/]/).at(-1)?.replace(/\.ts$/, '') ?? file;
</script>

<div class="highlights" class:phone={device.form === 'phone'} class:tv={device.form === 'tv'}>
  {#each [feed.starting, feed.missed] as list, i}
    {#if list.length}
      <h2>{i ? t('You might have missed') : t('Starting soon')}</h2>
      <div class="strip" data-focus-group>
        {#each list as { item, p } (item.id)}
          {@const reminder = library.hasReminder(item.id, p.start)}
          <button
            class="event"
            class:tv-row={device.form === 'tv'}
            onfocus={() => onfocus?.(item, p)}
            oncontextmenu={(e) => device.form === 'desktop' && programmeMenu(e, item, p, (row) => void store.tune(row, { fullscreen: true }))}
            onclick={() => i ? store.playReplay(item, p) : toggleReminder(item, p)}
          >
            <span class="station">
              <ChannelLogo channel={item.channel} size={27} /><span>{displayName(item.channel.name)}</span><time>{hm(p.start)}</time>
            </span>
            <b>{p.title}</b>
            <small>{i ? t('Replay') : reminder ? t('Cancel the reminder') : t('Remind me')}</small>
          </button>
        {/each}
      </div>
    {/if}
  {/each}
  {#if recordings.length && !store.locking}
    <h2>{t('Recordings')}</h2>
    <div class="strip" data-focus-group>
      {#each recordings as url (url)}
        <button
          class="event"
          class:tv-row={device.form === 'tv'}
          disabled={url === player.recording}
          onclick={() => {
            playPrompt.cancel();
            player.play({ url, id: url, title: title(url), live: false, subtitle: t('Recordings') });
            void player.expand();
          }}
        >
          <b>{title(url)}</b><small>{t('Play')}</small>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .highlights:empty {
    display: none;
  }
  .highlights {
    min-width: 0;
  }
  h2 {
    font-size: 18px;
    margin: 12px 0 6px;
  }
  .strip {
    display: flex;
    gap: 12px;
    overflow-x: auto;
    padding: 5px 2px 12px;
    scrollbar-width: thin;
  }
  .event {
    display: grid;
    gap: 8px;
    flex: none;
    width: 230px;
    text-align: left;
    background: var(--surface);
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: 14px;
  }
  .station {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--soft);
    font-size: 13px;
    min-width: 0;
  }
  time {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  b,
  .station span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    color: var(--accent);
    font-size: 13px;
  }
  .event:hover {
    background: var(--raised);
  }
  .tv .event {
    height: auto;
    font-size: 16px;
  }
  .tv .event:focus-visible :is(small, .station) {
    color: inherit;
  }
  .tv .strip,
  .phone .strip {
    scrollbar-width: none;
  }
  .phone h2 {
    padding: 0 16px;
  }
  .phone .strip {
    padding-inline: 16px;
  }
</style>
