/**
 * `sdk/index.ts` must load in a browser bundle (a wallet building a
 * `deposit`), so nothing it reaches may import `node:crypto`. The balance-tree
 * builder is reachable from it and hashes with `@noble/hashes` (pure JS), not
 * `node:crypto`.
 */

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const SDK = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** Every file `index.ts` reaches through relative imports and re-exports. */
function moduleGraph(entry: string): Map<string, string> {
  const files = new Map<string, string>();
  const pending = [entry];
  while (pending.length > 0) {
    const file = pending.pop()!;
    if (files.has(file)) continue;
    const text = readFileSync(file, 'utf8');
    files.set(file, text);
    for (const [, specifier] of text.matchAll(/\bfrom\s+['"](\.{1,2}\/[^'"]+)['"]/g)) {
      pending.push(resolve(dirname(file), specifier!));
    }
  }
  return files;
}

describe('sdk/index.ts', () => {
  it('reaches no node:crypto', () => {
    const files = moduleGraph(resolve(SDK, 'index.ts'));

    expect(files.size).toBeGreaterThan(0);
    expect([...files.keys()]).toContain(resolve(SDK, 'generated/client/index.ts'));
    expect([...files.keys()]).toContain(resolve(SDK, 'balanceTree.ts'));
    for (const [file, text] of files) {
      // A quoted specifier — an import, a re-export, a dynamic import or a
      // require — not a mention in a comment.
      expect(text, file).not.toMatch(/['"](node:)?crypto['"]/);
    }
    console.log(`sdk/index.ts module graph: ${files.size} files scanned`);
  });
});
