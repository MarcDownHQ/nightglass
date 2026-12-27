import type { Environment } from 'vitest/runtime';

/** Svelte compiled as in the app: without it, state is plain in the tests, and an object kept in it is still itself. */
export default {
  name: 'svelte-client',
  viteEnvironment: 'client',
  setup: () => ({ teardown() {} }),
} satisfies Environment;
