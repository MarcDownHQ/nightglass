import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { device, type Form } from './device.svelte';
import { describe, fingerprint, match, Receiver, Sender, validOffer, validTime, type Offer, type Media } from './handoff';
import { t } from './i18n.svelte';
import { nav } from './nav.svelte';
import { player, type MoveSettings } from './player.svelte';
import { playPrompt } from './playPrompt.svelte';
import { prefs } from './prefs';
import { store } from './store.svelte';
import { isViaHost } from './sync';
import { multiview } from './tilesState.svelte';
import { locked } from './widevine.svelte';

export const delays = [0, 3, 5, 10, 20, 30];

interface Peer {
  id: string;
  session?: string;
  name: Form;
  known: boolean;
  ready: boolean;
  code?: string;
}
interface Message {
  id: string;
  session: string;
  data: { type: string; offer?: Offer; token: string; request: string; position: number; delay: number; settings?: MoveSettings };
}
export interface Suggestion {
  peer: Peer;
  offer: Offer;
}

export function deviceName(peer: Peer) {
  const name = peer.name === 'tv' ? t('TV') : peer.name === 'phone' ? t('Phone') : t('Computer');
  return name + ' · ' + peer.id.slice(0, 4);
}

/** Only consult the local catalogue and episode metadata here. Asking for a playable
 * URL can itself acquire a subscription slot, so that must wait for "stopped". */
function unavailable(id: string, live = false) {
  return (store.loading.has(id) && !(live && store.progress[id])) || store.errors[id] || store.prompts[id] || !store.sources.some((s) => s.id === id);
}

export async function resolveOffer(o: Offer): Promise<{ media: Media; start: (position: number) => Promise<void> } | undefined> {
  // A browsing filter on the receiver shouldn't hide a configured provider.
  // Use the same channel visibility and PIN checks without changing the filter.
  const sources = store.sources.filter((s) => s.provider === o.provider);
  if (o.kind === 'live' || o.kind === 'replay') {
    const row = await match(o, store.channelsFrom(sources), (r) => r.channel);
    if (!row || locked(row.channel) || unavailable(row.source.id, true)) return;
    if (o.kind === 'live')
      return {
        media: { kind: 'live', item: row },
        start: async () => {
          nav.section = 'live';
          await store.tune(row, { fullscreen: true, transferred: true });
        },
      };
    const programme = store.programmes(row.channel).find((p) => p.start === o.start);
    if (programme && store.canReplay(row, programme)) return { media: { kind: 'replay', item: row, programme }, start: position => store.playReplay(row, programme, position) };
  } else if (o.kind === 'movie') {
    const row = await match(o, await store.named('movies', o.name, sources), (r) => r.movie);
    if (row && !locked(row.movie) && !unavailable(row.source.id) && (!row.movie.availableUntil || row.movie.availableUntil > store.now))
      return { media: { kind: 'movie', item: row }, start: position => store.playMovie(row, false, position) };
  } else {
    const row = await match(o, await store.named('series', o.name, sources), (r) => r.series);
    if (!row || unavailable(row.source.id)) return;
    const episodes = await store.episodes(row);
    for (const e of episodes) {
      if ((await fingerprint(row.source, row.series.id, e.id)) !== o.episode) continue;
      if (!locked(e) && (!e.availableUntil || e.availableUntil > store.now))
        return { media: { kind: 'episode', item: row, episode: e }, start: position => store.playEpisode(row, e, false, position) };
    }
  }
}

async function prepare(o: Offer) {
  return (await resolveOffer(o))?.start;
}

class Nearby {
  enabled = $state(false);

  /** What plays can go on elsewhere: a channel that comes through the host of a session only plays here. */
  get movable() {
    return this.enabled && !isViaHost(player.current?.item);
  }
  changing = $state(false);
  panel = $state<'devices' | 'move' | 'receive' | null>(null);
  peers = $state.raw<Peer[]>([]);
  offers = $state.raw<Suggestion[]>([]);
  suggestion = $state.raw<Suggestion | null>(null);
  delays = $state(prefs.json<Record<string, number>>('moveDelays', {}));
  busy = $state(false);
  error = $state('');
  private sender = new Sender();
  private receiver = new Receiver();
  private dismissed = new Set<string>();
  private sent: Offer | null = null;
  private generation = -1;
  private target = '';
  private until = 0;
  private listening = false;
  private lookup?: number;
  private timeout?: ReturnType<typeof setTimeout>;
  private timer?: ReturnType<typeof setInterval>;
  private polling?: Promise<void>;
  private finish?: (position: number) => Promise<void>;
  private localGeneration = -1;
  preflight?: ReturnType<typeof resolveOffer>;

  get idle() {
    return !player.current && !player.moving && !player.recording && !multiview.open && !store.together && !playPrompt.key && !nav.focusChannel;
  }

  get decoded() {
    return !!player.current?.url?.includes('nightglass-cdm://');
  }

  /** What plays is still opening: it can be moved in a moment. */
  get starting() {
    return player.loading || player.moving || !!playPrompt.key;
  }

  get transferable() {
    return !this.decoded && !player.loading && !player.error && !player.recording && !player.moving && !multiview.open && !store.together && !playPrompt.key
      ? player.current?.media
      : undefined;
  }

  async init() {
    if (prefs.get('nearby') === '1') await this.enable(true);
  }

  async enable(on: boolean) {
    if (this.changing) return;
    this.changing = true;
    clearInterval(this.timer);
    this.enabled = false;
    this.error = '';
    this.offers = [];
    this.peers = [];
    this.sent = null;
    this.sender.token = null;
    this.target = '';
    if (this.panel === 'receive') { this.cancel(); this.close(); }
    try {
      if (on && !this.listening) {
        await listen<Message>('nearby-message', ({ payload }) => void this.receive(payload));
        this.listening = true;
      }
      await invoke('nearby_enable', { name: on ? device.form : null });
      this.enabled = on;
      prefs.set('nearby', on ? '1' : null);
      if (on) {
        this.timer = setInterval(() => void this.poll(), 2000);
        void this.poll();
      }
    } catch {
      this.error = t('Local discovery unavailable. Check network permissions.');
    } finally {
      this.changing = false;
    }
  }

  open(panel: 'devices' | 'move') {
    this.error = '';
    this.panel = panel;
  }

  delayFor(id: string) {
    // Providers can observe the old connection briefly after the player releases it.
    const seconds = this.delays[id];
    return delays.includes(seconds) ? seconds : 3;
  }

  setDelay(id: string, seconds: number) {
    this.delays[id] = seconds;
    prefs.setJson('moveDelays', this.delays);
  }

  async trust(peer: Peer, trust: boolean) {
    try {
      await invoke('nearby_peer', { id: peer.id, session: peer.session ?? '', trust });
      this.peers = await invoke<Peer[]>('nearby_peers');
      if (!trust) this.offers = this.offers.filter((s) => s.peer.id !== peer.id);
    } catch {
      this.error = t('Connection changed. Check both screens again.');
    }
  }

  private send(p: Peer, data: object) {
    return invoke<void>('nearby_peer', { id: p.id, session: p.session, data });
  }

  private poll() {
    return (this.polling ??= this.update().finally(() => {
      this.polling = undefined;
    }));
  }

  private async update() {
    if (!this.enabled) return;
    try {
      const peers = await invoke<Peer[]>('nearby_peers');
      if (!this.enabled) return;
      this.peers = peers;
      const connected = (s: Suggestion) => peers.some((p) => p.ready && p.session === s.peer.session);
      this.offers = this.offers.filter(connected);
      if (this.suggestion && !connected(this.suggestion) && this.panel === 'receive') this.fail();
      const media = this.transferable;
      const generation = player.generation;
      if (this.target && (Date.now() >= this.until || !peers.some((p) => p.ready && p.session === this.target))) this.target = '';
      if (!media || this.generation !== generation) {
        this.sent = null;
        this.target = '';
        this.sender.token = null;
      }
      if (media && !this.sent) {
        const offer = await describe(media);
        if (!offer || this.transferable !== media || player.generation !== generation) return;
        this.sent = offer;
        this.generation = generation;
        this.sender.token = offer.token;
      }
      for (const peer of peers.filter((p) => p.ready)) {
        const offer =
          this.sent && (!this.target || peer.session === this.target)
            ? {
                ...this.sent,
                position: player.livePosition,
                duration: this.sent.kind !== 'live' && validTime(player.duration) ? player.duration : undefined,
                requested: !!this.target,
              }
            : null;
        await this.send(peer, { type: 'offer', offer }).catch(() => {});
      }
    } catch {
      this.error = t('Connection changed. Check both screens again.');
    }
  }

  async move(peer: Peer) {
    if (!this.transferable || !peer.session) return;
    await this.poll();
    if (!this.sent || !this.transferable || this.generation !== player.generation) {
      this.error = t('Could not confirm the handoff.');
      return;
    }
    this.target = peer.session;
    this.until = Date.now() + 60000;
    this.sent = { ...this.sent, token: crypto.randomUUID() };
    this.sender.token = this.sent.token;
    this.panel = null;
    void this.poll();
    player.notify(t('Confirm on {name}', { name: deviceName(peer) }), 4500);
  }

  private async release(peer: Peer, data: Message['data']) {
    const media = this.transferable;
    const { token, request } = data;
    if (
      !media ||
      this.generation !== player.generation ||
      (this.target && this.target !== peer.session) ||
      typeof request !== 'string' ||
      request.length !== 36
    )
      return;
    const position = player.livePosition;
    const settings = player.moveSettings();
    const delay = this.delayFor(media.item.source.id);
    const generation = player.generation;
    try {
      if (!(await this.sender.release(token, () => player.releaseForMove()))) return;
      // Keep the final permission to play on the sender during a provider's grace period.
      // A reconnect, a new local play or a lost link invalidates the permission.
      if (delay) {
        await this.send(peer, { type: 'waiting', token, request, delay });
        await new Promise((resolve) => setTimeout(resolve, delay * 1000));
      }
      if (!this.enabled || !this.idle || player.generation !== generation) throw Error('Playback changed');
      await this.send(peer, { type: 'stopped', token, request, position, settings });
      player.notify(t('Playback stopped for {name}', { name: deviceName(peer) }), 4000);
    } catch {
      await this.send(peer, { type: 'failed', token, request }).catch(() => {});
      player.notify(t('Could not confirm the handoff.'), 5000);
    }
  }

  private async receive({ session, id, data }: Message) {
    const peer = this.peers.find((p) => p.id === id && p.session === session && p.ready);
    if (!this.enabled || !peer || !data) return;
    if (data.type === 'offer') {
      this.offers = this.offers.filter((s) => s.peer.id !== peer.id);
      if (!validOffer(data.offer) || this.dismissed.has(data.offer.token)) return;
      const suggestion = { peer, offer: data.offer };
      this.offers = [...this.offers, suggestion].sort((a, b) => a.peer.id.localeCompare(b.peer.id));
      if (data.offer.requested && this.idle && !this.panel && !document.hidden && !document.querySelector('[role=dialog]')) this.ask(suggestion);
    } else if (data.type === 'decline' && this.target === session && this.sent?.token === data.token) {
      this.target = '';
    } else if (data.type === 'take') await this.release(peer, data);
    else if (data.type === 'waiting' && this.receiver.matches({ session, token: data.token, request: data.request })) {
      if (!data.delay || !delays.includes(data.delay)) return this.fail();
      clearTimeout(this.timeout);
      this.timeout = setTimeout(() => this.fail(), (data.delay + 8) * 1000);
    } else if ((data.type === 'stopped' || data.type === 'failed') && this.receiver.consume({ session, token: data.token, request: data.request })) {
      clearTimeout(this.timeout);
      if (data.type !== 'stopped' || !validTime(data.position)) return this.fail();
      const start = this.finish;
      if (!start || !this.suggestion) return;
      const offer = this.suggestion.offer;
      const ready = await prepare(offer).catch(() => undefined);
      if (start !== this.finish) return;
      if (
        !ready ||
        !this.idle ||
        this.localGeneration !== player.generation ||
        !this.enabled ||
        document.hidden ||
        !this.peers.some((p) => p.ready && p.session === session)
      )
        return this.fail();
      player.error = null;
      const playback = ready(data.position);
      const request = playPrompt.request;
      this.lookup = request;
      try {
        await playback;
        if (start !== this.finish || !playPrompt.wanted(request)) return;
        if (player.current && player.generation === this.localGeneration + 1) {
          player.restoreMove(data.settings, data.position);
        } else if (!player.current) {
          player.notify(t('Playback failed. Start a new handoff from the other device.'), 5000);
        }
      } catch {
        player.notify(t('Could not confirm the handoff.'), 5000);
      } finally {
        if (start === this.finish) {
          this.cancel();
          this.close();
        }
      }
    }
  }

  ask(s: Suggestion) {
    this.suggestion = s;
    this.panel = 'receive';
    this.error = '';
  }

  async confirm(s: Suggestion) {
    if (this.busy || !this.idle) return;
    this.localGeneration = player.generation;
    this.busy = true;
    this.error = '';
    this.preflight = resolveOffer(s.offer);
    const start = (await this.preflight.catch(() => undefined))?.start;
    if (this.suggestion !== s || !this.busy) return;
    if (!start) {
      this.preflight = undefined;
      this.busy = false;
      this.error = t('Check the source, sign-in and access on this device. The other player is unchanged.');
      return;
    }
    if (
      !this.idle ||
      this.localGeneration !== player.generation ||
      document.hidden ||
      !this.enabled ||
      !s.peer.session ||
      !this.offers.some((x) => x.offer.token === s.offer.token && x.peer.session === s.peer.session)
    )
      return this.fail();
    const ticket = { session: s.peer.session, token: s.offer.token, request: crypto.randomUUID() };
    this.receiver.pending = ticket;
    this.finish = start;
    this.timeout = setTimeout(() => this.fail(), 15000);
    try {
      await this.send(s.peer, { type: 'take', token: ticket.token, request: ticket.request });
    } catch {
      this.fail();
    }
  }

  private fail() {
    this.cancel();
    this.error = t('Could not confirm the handoff.');
  }

  private cancel() {
    if (this.lookup !== undefined && playPrompt.wanted(this.lookup) && playPrompt.key) playPrompt.cancel();
    this.lookup = undefined;
    this.preflight = undefined;
    clearTimeout(this.timeout);
    this.receiver.pending = null;
    this.finish = undefined;
    this.busy = false;
  }

  close() {
    if (this.busy) return;
    if (this.suggestion) {
      const token = this.suggestion.offer.token;
      if (this.suggestion.offer.requested)
        void this.send(this.suggestion.peer, { type: 'decline', token }).catch(() => {});
      this.dismissed.add(token);
      if (this.dismissed.size > 128) this.dismissed.delete(this.dismissed.values().next().value!);
      this.offers = this.offers.filter((s) => s.offer.token !== token);
    }
    this.suggestion = null;
    this.panel = null;
    this.cancel();
  }
}

export const nearby = new Nearby();
