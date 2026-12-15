import { ANDROID, IOS } from './lib/platform';
import { mount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './app.css';
import { device } from './lib/device.svelte';

if (IOS) document.documentElement.classList.add('ios');
else if (ANDROID) document.documentElement.classList.add('android');
else if (/Linux/.test(navigator.userAgent)) document.documentElement.classList.add('linux');

// The PiP window loads this page too: it gets its own small view, and none of the app's modules
// (loading the player would stop mpv).
const target = document.getElementById('app')!;
if (getCurrentWindow().label === 'pip') void import('./PipView.svelte').then((m) => mount(m.default, { target }));
else void device.init().then(() => import('./App.svelte')).then((m) => mount(m.default, { target }));
