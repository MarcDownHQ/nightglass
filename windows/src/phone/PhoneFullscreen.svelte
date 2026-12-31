<script lang="ts">
  import { nearby } from '../lib/nearby.svelte';
  import { friendly } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { sync } from '../lib/sync.svelte';
  import { playPrompt } from '../lib/playPrompt.svelte';
  import { store } from '../lib/store.svelte';
  import { clock, displayName } from '../lib/theme';
  import UpNext from '../lib/UpNext.svelte';
  import PhoneVideo from './PhoneVideo.svelte';
  import { hasTracks, phone, same, tracksSheet } from './state.svelte';

  /** The whole screen to the picture, turned to landscape: a tap brings the controls, which leave by themselves. */
  let shown = $state(true);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let scrub = $state<number | null>(null);

  const current = $derived(player.current);
  const live = $derived(!!current?.live);
  /** What plays, by the row it was picked from: the next one is named once it is there. */
  const item = $derived(phone.item && current?.item && same(phone.item, current.item) ? phone.item : current?.item);
  const np = $derived(item ? store.nowNext(item.channel) : {});
  const title = $derived(live ? displayName(item?.channel.name ?? current?.title ?? '') : (current?.title ?? ''));
  const subtitle = $derived(live ? (np.now?.title ?? '') : (current?.subtitle ?? ''));
  const min = $derived(live ? player.cacheStart : 0);
  const max = $derived(live ? player.liveEdge : player.duration);
  const span = $derived(max - min);
  /** Live TV: a bar only once there is something to go back to. */
  const seekable = $derived(player.seekable && (live ? span > 15 : span > 0));
  const at = $derived(scrub ?? (live && !player.behind ? max : player.time));
  const share = $derived(span > 0 ? Math.min(1, Math.max(0, (at - min) / span)) : 0);

  const stamp = $derived(live ? `−${clock(Math.max(0, max - at))}` : clock(at));

  function poke() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (!player.paused && !player.error && scrub === null && !phone.sheet) shown = false;
      else poke();
    }, 3500);
  }

  $effect(() => {
    poke();
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (phone.locked && !player.error) return player.reserve();
  });

  let lastTap=0;
  let lastSide=false;
  let downAt:number|null=null;

  function startSwipe(e:PointerEvent){
    downAt=e.isPrimary && !(e.target as Element).closest('button,[role=slider]')?e.clientY:null;
  }

  function endSwipe(e:PointerEvent){
    if (!phone.locked && downAt!==null && e.clientY-downAt>80)phone.leaveFullscreen();
    downAt=null;
  }

  function tap(e: MouseEvent) {
    if ((e.target as Element).closest('button, [role=slider]')) return poke();
    const right=e.clientX>innerWidth/2;
    if(!phone.locked && seekable && lastTap && performance.now()-lastTap<330 && lastSide===right){
      if(!right||!live||player.behind)player.seek(right?10:-10);
      lastTap=0;
      shown=true;
      return poke();
    }
    lastSide=right;
    lastTap=performance.now();
    shown = !shown;
    if (shown) poke();
  }

  function zap(delta: number) {
    const list = phone.zap.list;
    const i = store.standing(list);
    // From a channel the list does not have, as one the host passes on, to its first or its last.
    const to = i < 0 ? list.at(delta > 0 ? 0 : -1) : list[(i + delta + list.length) % list.length];
    if (to) phone.watch(to);
  }

  function valueAt(e: PointerEvent) {
    const { left, width } = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return min + span * Math.min(1, Math.max(0, (e.clientX - left) / width));
  }

  let pointer: number | null = null;

  function resetScrub(e?: PointerEvent) {
    if (e && pointer !== e.pointerId) return;
    pointer = null;
    scrub = null;
  }

  $effect(() => {
    void [current, player.error];
    resetScrub();
  });

  function down(e: PointerEvent) {
    if (pointer !== null || !e.isPrimary) return;
    pointer = e.pointerId;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    scrub = valueAt(e);
  }

  function move(e: PointerEvent) {
    if (pointer === e.pointerId) scrub = valueAt(e);
  }

  function up(e: PointerEvent) {
    if (pointer !== e.pointerId) return;
    if (scrub !== null) player.seekTo(scrub);
    resetScrub();
    poke();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft') player.seek(-10);
    else if (e.key === 'ArrowRight') player.seek(10);
    else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="full" inert={!!phone.sheet} class:shown onclick={tap} onpointerdown={startSwipe} onpointerup={endSwipe}>
  <PhoneVideo />
  {#if player.error && !playPrompt.key}
    <div class="cover">
      <p>{friendly(player.error)}</p>
      <button class="ph-btn" onclick={() => player.retry()}>{t('Try again')}</button>
    </div>
  {:else if player.error || player.loading || player.buffering}
    <div class="wait" class:cover={player.error || player.loading}>
      <span class="ph-spinner"></span>
      {#if player.reconnecting}<p>{t('Reconnecting…')}</p>{:else if player.error}<p>{player.awaited}</p>{/if}
    </div>
  {/if}

  {#if phone.locked && !player.error}
    {#if shown}<button class="unlock ph-btn" onclick={()=>{phone.locked=false;poke()}}>{t('Unlock controls')}</button>{/if}
  {:else if shown || player.error}
    <div class="hud" class:failed={!!player.error}>
      <header>
        <button class="ph-icon" aria-label={t('Back')} onclick={() => phone.leaveFullscreen()}>&#xE72B;</button>
        <div class="names">
          <h1 class="display">{title}</h1>
          {#if subtitle}<p>{subtitle}</p>{/if}
        </div>
        {#if !player.error}
        {#if nearby.movable}<button class="ph-icon" aria-label={t('Move playback')} onclick={() => nearby.open('move')}>&#xE8AB;</button>{/if}
        <button class="ph-icon" aria-label={t('Lock controls')} onclick={()=>{phone.locked=true;shown=false}}>&#xE72E;</button>
        {#if hasTracks()}
          <button class="ph-icon" aria-label={t('Quality, audio and subtitles')} onclick={tracksSheet}>&#xE7F0;</button>
        {/if}
        {/if}
      </header>

      {#if !player.error}
        <div class="centre">
          {#if live && phone.zap.list.length}<button class="ph-icon" aria-label={t('Previous channel')} onclick={() => zap(-1)}>&#xE892;</button>{/if}
          <button class="ph-icon skip" aria-label={t('Back 10 seconds')} disabled={!seekable} onclick={() => player.seek(-10)}>&#xED3C;</button>
          <button class="ph-icon play" aria-label={player.paused ? t('Play') : t('Pause')} onclick={() => player.togglePause()}>{player.paused ? '' : ''}</button>
          <button class="ph-icon skip" aria-label={t('Forward 10 seconds')} disabled={!seekable || (live && !player.behind)} onclick={() => player.seek(10)}>&#xED3D;</button>
          {#if live && phone.zap.list.length}<button class="ph-icon" aria-label={t('Next channel')} onclick={() => zap(1)}>&#xE893;</button>{/if}
        </div>
      {/if}

      <footer>
        {#if player.error}
          <span class="gap"></span>
        {:else if seekable}
          {#if !live || player.behind}<span class="mono time">{stamp}</span>{/if}
          <div
            class="bar"
            role="slider"
            tabindex="0"
            aria-label={t('Position')}
            aria-valuemin={0}
            aria-valuemax={Math.round(span)}
            aria-valuenow={Math.round(at - min)}
            aria-valuetext={clock(at - min)}
            onpointerdown={down}
            onpointermove={move}
            onpointerup={up}
            onpointercancel={resetScrub}
            onlostpointercapture={resetScrub}
            {onkeydown}
          >
            <span class="track"><span class="fill" style:width="{share * 100}%"></span></span>
            <span class="thumb" class:held={scrub !== null} style:left="{share * 100}%"></span>
            {#if scrub !== null}<span class="tip mono" style:left="{share * 100}%">{stamp}</span>{/if}
          </div>
        {:else}
          <span class="gap"></span>
        {/if}
        {#if live && !player.error}
          <button class="edge" class:behind={player.behind > 0} class:pending={player.loading} disabled={!player.behind} onclick={() => player.goLive()}>
            <i></i>{player.behind > 0 ? t('Back to live') : t('Live')}
          </button>
        {:else if !live}
          {#if !player.error}<span class="mono time">{clock(player.duration)}</span>{/if}
          {#if current?.next}
            {@const next = current.next}
            <button class="edge behind" onclick={() => next.play()}><span aria-hidden="true" class="icon">&#xE893;</span>{t('Next episode')}</button>
          {/if}
        {/if}
      </footer>
    </div>
  {:else}
    <UpNext />
  {/if}
</div>

<style>
  .unlock{position:absolute;inset:auto 50% 20px auto;transform:translateX(50%);background:var(--raised)}
  .full {
    touch-action:none;
    position: fixed;
    inset: 0;
    z-index: 40;
    color: #fff;
  }
  .wait,
  .cover {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 0 15%;
    text-align: center;
    text-wrap: balance;
    font-size: 15px;
    line-height: 1.4;
  }
  /* Around the play button, and under it. */
  .wait .ph-spinner {
    width: 76px;
    height: 76px;
  }
  .wait p {
    position: absolute;
    top: calc(50% + 50px);
  }
  .cover {
    background: #000;
  }
  .hud {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: max(14px, var(--inset-top)) max(12px, var(--inset-right)) max(12px, var(--inset-bottom)) max(12px, var(--inset-left));
    background: rgb(0 0 0 / 0.5);
    animation: ph-fade-in 0.15s ease-out;
  }
  .hud.failed { pointer-events: none; background: none; }
  .hud.failed :is(header, footer button) { pointer-events: auto; }
  .hud .ph-icon {
    color: #fff;
    font-size: 22px;
  }
  .hud .ph-icon:active {
    background: rgb(255 255 255 / 0.18);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .names {
    flex: 1;
    min-width: 0;
  }
  h1 {
    font-size: 19px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .names p {
    font-size: 14px;
    color: rgb(255 255 255 / 0.75);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .centre {
    position: absolute;
    inset: 50% 0 auto;
    transform: translateY(-50%);
    display: flex;
    align-items: center;
    justify-content: center;
    gap: clamp(12px, 5vw, 44px);
  }
  @media (max-width: 360px) {
    .centre { gap: 8px; }
  }
  .centre .skip {
    width: 56px;
    height: 56px;
    font-size: 30px;
  }
  .centre .play {
    width: 72px;
    height: 72px;
    font-size: 30px;
    background: rgb(255 255 255 / 0.16);
  }
  footer {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 0 8px;
  }
  .gap {
    flex: 1;
  }
  .time {
    flex: none;
    min-width: 44px;
    font-size: 14px;
    text-align: center;
  }
  .bar {
    position: relative;
    flex: 1;
    height: 44px;
    touch-action: none;
  }
  .bar:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: var(--r-s);
  }
  .track {
    position: absolute;
    inset: 20px 0 auto;
    height: 4px;
    border-radius: 2px;
    background: rgb(255 255 255 / 0.3);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .thumb {
    position: absolute;
    top: 14px;
    width: 16px;
    height: 16px;
    margin-left: -8px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.12s;
  }
  .thumb.held {
    transform: scale(1.4);
  }
  .tip {
    position: absolute;
    bottom: 40px;
    padding: 5px 10px;
    border-radius: 9px;
    background: rgb(0 0 0 / 0.78);
    font-size: 15px;
    font-weight: 600;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .edge {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 14px;
    border-radius: 22px;
    font-size: 14px;
    font-weight: 600;
    color: #fff;
  }
  .edge i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--live);
  }
  .edge.pending {
    visibility: hidden;
  }
  .edge.behind {
    background: rgb(255 255 255 / 0.16);
  }
  .edge.behind i {
    background: rgb(255 255 255 / 0.5);
  }
  .edge.behind:active {
    background: rgb(255 255 255 / 0.3);
  }
  .edge .icon {
    font-size: 15px;
  }
</style>
