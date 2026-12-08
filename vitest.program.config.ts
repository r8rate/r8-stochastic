import { defineConfig } from 'vitest/config';

/**
 * The program suite (LiteSVM). Kept separate from the root `npm test`: that
 * suite must never need a built `.so`, and this one must never be skipped
 * because the other is green.
 */
export default defineConfig({
  test: {
    include: ['tests/**/*.test.ts'],
    testTimeout: 120_000,
    hookTimeout: 120_000,
    // One FORK per file: `litesvm`'s native module is process-global, so a
    // fork per file is what isolates it. Parallel forks are safe on Node ≥ 23
    // (ABI ≥ 131) — docs/agents/build-and-test.md.
    pool: 'forks',
    isolate: true,
  },
});
