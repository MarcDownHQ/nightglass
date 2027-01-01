import { getCurrentWebview } from '@tauri-apps/api/webview';
import { prefs } from './prefs';

export type StartScreen = 'home' | 'live' | 'last';

/** The Settings window's choices. */
class Options {
  /** Where the app opens: Home, Live, or Live playing the last channel. */
  startScreen = $state<StartScreen>(prefs.json('startScreen', 'home'));
  startFullscreen = $state<boolean>(prefs.json('startFullscreen', false));
  /** Size of the whole interface, 1 = 100 %. For a TV across the room. */
  zoom = $state<number>(prefs.json('zoom', 1));
  /** Hours between two automatic reloads of the catalogs and guides while the app runs; 0: at launch only. */
  refreshHours = $state<number>(prefs.json('refreshHours', 12));
  /** Live: the picture as large as the window allows, the channel list still beside it. */
  cinema = $state<boolean>(prefs.json('cinema', true));
  /** The channel list down to its logos, independently of the categories. */
  slimList = $state<boolean>(prefs.json('slimList', false));
  /** TV Live: the channels as a wall of tiles instead of a list beside the details of one. */
  liveTiles = $state<boolean>(prefs.json('liveTiles', false));
  titleRows = $state<boolean>(prefs.json('titleRows', false));
  /** Watching together: what this app hosts is passed on to the viewers who cannot open it. Live channels then play
   * through the app, which keeps their last minute. */
  restream = $state<boolean>(prefs.json('restream', false));

  set<K extends 'startScreen' | 'startFullscreen' | 'zoom' | 'refreshHours' | 'cinema' | 'slimList' | 'liveTiles' | 'titleRows' | 'restream'>(key: K, value: (typeof this)[K]) {
    this[key] = value;
    prefs.setJson(key, value);
    if (key === 'zoom') void this.applyZoom();
  }

  /** ±10 % steps, between 70 % and 200 %. */
  stepZoom(delta: number) {
    this.set('zoom', Math.round(Math.min(2, Math.max(0.7, this.zoom + delta)) * 10) / 10);
  }

  async applyZoom() {
    try {
      await getCurrentWebview().setZoom(this.zoom);
    } catch (e) {
      console.warn(`zoom: ${e}`);
    }
  }
}

export const options = new Options();
