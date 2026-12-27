import { fileURLToPath } from 'node:url';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  envPrefix: 'NIGHTGLASS_PUBLIC_',
  clearScreen: false,
  // Cargo's build output is locked while it compiles; the Rust side has its own watcher.
  server: { port: 5173, strictPort: true, watch: { ignored: ['**/target/**', '**/src-tauri/**', '**/core/**'] } },
  test: {
    environment: './src/lib/clientEnvironment.ts',
    // Node gets the server's Svelte, whose `untrack` does not untrack.
    alias: [{ find: /^svelte$/, replacement: fileURLToPath(new URL('node_modules/svelte/src/index-client.js', import.meta.url)) }],
  },
  build: { target: process.env.TAURI_ENV_PLATFORM === 'ios' ? 'safari15' : 'chrome105' },
});
