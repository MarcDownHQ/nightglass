import { Channel, invoke } from '@tauri-apps/api/core';
import { t } from './i18n.svelte';
import { MOBILE } from './platform';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { isViaHost } from './sync';

interface Tv {
  id: string;
  name: string;
}

function failure(error: unknown) {
  switch (error) {
    case 'missing': return t('Install bubo-nightglass on this computer to cast to a TV.');
    case 'draining': return t('The previous stream is still closing. Try again in a moment.');
    case 'blocked': return t('This channel can’t be cast. It may be protected or restricted by the provider.');
    case 'timeout': return t('Casting timed out. Check that the TV is available.');
    case 'helper': return t('Could not communicate with bubo-nightglass.');
    case 'connect': return t('Could not start casting. Check the TV and its network connection.');
    default: return t('Could not open this channel for casting.');
  }
}

class Cast {
  private session = $state.raw<{ id: string; generation: number }>();
  tvs = $state.raw<Tv[]>();
  connecting = $state('');
  active = $state('');
  error = $state('');

  get item() {
    if (MOBILE || !navigator.userAgent.includes('Linux')) return;
    const p = player.current;
    const item = p?.item;
    if (!p?.live || !item || item.playback || item.channel.protected || p.drm || isViaHost(item) || player.moving || player.stopped || player.loading) return;
    if (!store.has(item) || !store.sources.some((s) => s.id === item.source.id && s.cacheRevision === item.source.cacheRevision)) return;
    if (store.catalogs[item.source.id]?.channels.find((c) => c.id === item.channel.id)?.protected) return;
    return item;
  }

  get dialog() {
    return !!this.session && !this.active;
  }

  watch() {
    $effect(() => this.check());
    $effect(() => () => this.close());
  }

  check() {
    if (this.session && (player.generation !== this.session.generation || !this.item)) this.close();
  }

  close() {
    const session = this.session;
    this.session = undefined;
    this.tvs = undefined;
    this.error = this.connecting = this.active = '';
    if (session) void invoke('cast_stop', { id: session.id }).catch(() => player.notify(t('Could not communicate with bubo-nightglass.')));
  }

  async open() {
    this.close();
    if (!this.item) return;
    const session = { id: crypto.randomUUID(), generation: player.generation };
    this.session = session;
    try {
      const tvs = await invoke<Tv[]>('cast_list', { id: session.id });
      if (this.session === session) this.tvs = tvs;
    } catch (e) {
      if (this.session === session) this.error = failure(e);
    }
  }

  async start(tv: Tv) {
    const session = this.session;
    const item = this.item;
    if (!session || !item || this.connecting || this.active || !this.tvs?.includes(tv)) return;
    const wanted = () => this.session === session && session.generation === player.generation && this.item === item;
    if (!wanted()) return;
    if (store.limit(item.source.id) === 1) {
      this.error = t('This account allows one stream at a time, and it is playing here.');
      return;
    }
    const { id } = session;
    this.connecting = tv.name;
    try {
      await store.prepareCast(item, id, wanted);
      if (!wanted()) return;
      const ready = new Channel<void>();
      ready.onmessage = () => {
        if (!wanted()) return;
        this.connecting = '';
        this.active = tv.name;
        player.notify(t('Casting to {name}', { name: tv.name }));
      };
      await invoke('cast_run', { id, tv: tv.id, ready });
    } catch (e) {
      if (wanted() && !this.active) {
        this.error = failure(e);
        this.connecting = '';
        return;
      }
    }
    if (this.session === session) {
      if (this.active) player.notify(t('Casting to {name} ended.', { name: tv.name }));
      this.close();
    }
  }
}

export const cast = new Cast();
