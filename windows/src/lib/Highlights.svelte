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
  import { recordingInfo } from './recordings';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { displayName, hm, whenLabel } from './theme';

  let { feed, onfocus }: { feed: HomeFeed; onfocus?: (item: LiveItem, p: Programme) => void } = $props();
  let recordings = $state.raw<string[]>([]);
  $effect(() => {
    if (MOBILE || player.recording || store.locking) return;
    void invoke<string[]>('recordings')
      .then((files) => (recordings = files))
      .catch(() => {});
  });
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
              <ChannelLogo channel={item.channel} size={27} /><span>{displayName(item.channel.name)}</span><time>{i ? whenLabel(p.start, store.now) : hm(p.start)}</time>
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
        {@const info = recordingInfo(url)}
        <button
          class="event"
          class:tv-row={device.form === 'tv'}
          disabled={url === player.recording}
          onclick={() => {
            playPrompt.cancel();
            player.play({ url, id: url, title: info.title, live: false, subtitle: info.when || t('Recordings') });
            void player.expand();
          }}
        >
          <b>{info.title}</b>
          {#if info.when}<span class="when mono">{info.when}</span>{/if}
          <small>{t('Play')}</small>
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
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
  }
  h2:not(:first-child) {
    margin-top: 16px;
  }
  .strip {
    display: flex;
    gap: 14px;
    overflow-x: auto;
    padding: 4px var(--edge);
    margin: -4px calc(-1 * var(--edge));
    scroll-padding-inline: var(--edge);
    scrollbar-width: none;
  }
  .event {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 8px;
    flex: none;
    width: 240px;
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
    flex: none;
    margin-left: auto;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  b,
  .station span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .when {
    font-size: 13px;
    color: var(--muted);
  }
  small {
    color: var(--accent);
    font-size: 13px;
  }
  .event:hover {
    background: var(--raised);
  }
  .event b {
    font-size: 15px;
    font-weight: 600;
  }
  .tv,
  .phone {
    gap: 0;
  }
  .tv h2 {
    margin: 6px 14px 0;
    font-size: 16px;
    font-weight: 650;
    color: var(--soft);
  }
  .tv .strip {
    margin: 0;
    padding: 12px var(--safe-x) 12px 14px;
    scroll-padding: 0 70px 0 14px;
  }
  .tv .strip .event {
    display: grid;
    width: 220px;
    padding: 14px;
    background: var(--surface);
  }
  .tv .strip .event:focus {
    background: var(--lit);
  }
  .tv .event:focus-visible :is(small, .station, .when) {
    color: inherit;
  }
  .phone h2 {
    display: flex;
    align-items: center;
    min-height: 40px;
    margin-top: 26px;
    padding: 0 16px;
    font-weight: 650;
  }
  .phone .strip {
    gap: 10px;
    margin: 0;
    padding: 4px 16px 2px;
    scroll-padding-inline: 16px;
  }
  .phone .event {
    width: 236px;
    border: 0;
    border-radius: var(--r-m);
  }
  .phone .event:active {
    background: var(--hover);
  }
</style>
