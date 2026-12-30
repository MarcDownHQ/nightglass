<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import { untrack } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { episodeLine } from '../lib/library.svelte';
  import { nearby, deviceName, resolveOffer, type Suggestion } from '../lib/nearby.svelte';
  import type { Media } from '../lib/handoff';
  import { store } from '../lib/store.svelte';
  import { clock, displayName, hm, progress } from '../lib/theme';
  import ChannelLogo from '../lib/ChannelLogo.svelte';

  let { suggestion, home = false }: { suggestion: Suggestion; home?: boolean } = $props();
  const offer = $derived(suggestion.offer);
  const token = $derived(offer.token);
  const replay = $derived(offer.kind === 'replay');
  let media = $state.raw<Media>();
  let failed = $state('');

  // Refreshes change the position every two seconds. Resolve the local artwork
  // once per offer and never use an image address supplied by another device.
  $effect(() => {
    void token;
    void store.catalogs;
    void store.locking;
    if (replay) void store.guide;
    let active = true;
    media = undefined;
    untrack(() => {
      // Home has already requested confirmation. Reuse its preflight for
      // the dialog rather than fetching the episode catalogue a second time.
      const lookup = nearby.preflight ?? resolveOffer(offer);
      void lookup.then(result => {
        if (active) media = result?.media;
      }).catch(() => {});
    });
    return () => { active = false; };
  });

  const channel = $derived(media?.kind === 'live' || media?.kind === 'replay' ? media.item.channel : null);
  const programme = $derived(media?.kind === 'replay' ? media.programme : channel ? store.nowNext(channel).now : null);
  const art = $derived(media?.kind === 'movie' ? media.item.movie.poster :
    media?.kind === 'episode' ? media.episode.thumbnail ?? media.item.series.poster : programme?.artwork);
  const line = $derived(media?.kind === 'episode' ? episodeLine(media.episode) :
    channel ? displayName(channel.name) : media?.item.source.name ?? offer.provider);
  const duration = $derived(offer.duration || (media?.kind === 'episode' ? media.episode.duration :
    media?.kind === 'movie' ? media.item.movie.duration : programme ? programme.end - programme.start : 0));
  const live = $derived(offer.kind === 'live');

  function accept() {
    // Opening the dialog removes the Home card and invalidates its props.
    const selected = suggestion;
    if (home) nearby.ask(selected);
    void nearby.confirm(selected);
  }

  function dismiss() {
    if (home) nearby.ask(suggestion);
    nearby.close();
  }
</script>

<section class="feature" class:home data-focus-group>
  <div class="art">
    {#if art && failed !== art}
      {#key art}<img src={artwork.src(art)} alt="" referrerpolicy="no-referrer" onerror={() => failed = art} />{/key}
    {:else if channel}
      <ChannelLogo {channel} size={116} />
    {:else}
      <span class="icon fallback" aria-hidden="true">&#xE714;</span>
    {/if}
  </div>
  <div class="copy">
    <div class="source"><span aria-hidden="true" class="icon">&#xE7F4;</span>{t('Continue from {name}', { name: deviceName(suggestion.peer) })}</div>
    <h1 class="display">{programme?.title || offer.name}</h1>
    <p>{line}</p>
    <div class="elapsed mono">
      {#if live && programme}
        <span class="tv-progress"><span style:width="{100 * progress(programme, store.now)}%"></span></span>
        {hm(programme.start)} – {hm(programme.end)}
      {:else if live}
        {t('Live')}
      {:else}
        {#if duration}
          <span class="tv-progress"><span style:width="{Math.min(100, 100 * offer.position / duration)}%"></span></span>
        {/if}
        {clock(offer.position)}{duration ? ' / ' + clock(duration) : ''}
      {/if}
    </div>
    <div class="actions">
      <button class="tv-pill" data-focus-default disabled={nearby.busy || !nearby.idle} onclick={accept}>
        <span aria-hidden="true" class="icon">&#xE768;</span>{nearby.busy ? t('Moving playback…') : t('Continue on TV')}
      </button>
      <button class="tv-pill" disabled={nearby.busy} onclick={dismiss}>{t('Not now')}</button>
    </div>
    {#if !home && nearby.error}
      <small role="alert">{nearby.error}</small>
    {:else}
      <small>{t('The other player will stop before this device starts.')}</small>
    {/if}
  </div>
</section>

<style>
  .feature {
    position: relative;
    isolation: isolate;
    overflow: hidden;
    background: var(--ink);
    padding: 38px 34px;
    color: var(--text);
  }
  .art {
    position: absolute;
    inset: 0 0 0 26%;
    z-index: -1;
    display: grid;
    place-items: center;
    padding-left: 26%;
    background: radial-gradient(ellipse at 68% 40%, #324466, #121b30 62%, var(--ink));
  }
  .art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 50% 32%; }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, var(--ink), rgb(9 11 16 / .77) 30%, transparent 72%),
      linear-gradient(0deg, rgb(9 11 16 / .66), transparent 50%);
  }
  .fallback { font-size: 94px; color: var(--accent); opacity: .7; }
  .copy { max-width: 64%; }
  .source, .actions, .elapsed { display: flex; gap: 12px; align-items: center; }
  .source { color: var(--accent); font-weight: 650; font-size: 16px; }
  h1, p { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  h1 { margin: 18px 0 7px; font-size: 38px; line-height: 1.12; }
  p { color: var(--soft); margin: 0; font-size: 17px; }
  .elapsed { margin: 18px 0 20px; font-size: 14px; color: var(--soft); }
  .elapsed .tv-progress { width: 216px; height: 4px; background: #ffffff38; }
  small { display: block; margin-top: 15px; color: var(--soft); font-size: 14px; }
  [role=alert] { color: var(--live); }
  .home { padding: 12px 24px; border-radius: 14px; }
  .home h1 { margin: 7px 0 4px; font-size: 30px; }
  .home .elapsed { margin: 9px 0 12px; }
  .home small { margin-top: 8px; }
</style>
