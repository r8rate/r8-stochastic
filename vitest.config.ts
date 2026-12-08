import { defineConfig } from 'vitest/config';

/**
 * `npm test`: the SDK's own suite. It needs no built `.so` — it reads only
 * what is committed under `sdk/` — so it runs before any build exists.
 */
export default defineConfig({
  test: {
    include: ['sdk/tests/**/*.test.ts'],
  },
});
