/**
 * Generate the SDK's Codama client — every instruction builder, every account
 * decoder, every PDA derivation, out of the IDL rather than by hand.
 *
 * A hand-written builder can disagree with the IDL and no test notices.
 * r8-contracts has the scar: `@coral-xyz/anchor`'s coder took camelCase
 * argument keys without an error and silently emitted a SHORTER buffer with
 * the unmatched fields zeroed. Generation removes that class of defect,
 * because the IDL is the only thing the builders can be derived from.
 *
 * The IDL is read from `sdk/generated/idl.ts`, the embedded value
 * `npm run sdk:generate` writes out of `target/idl/r8_stochastic.json`. That keeps
 * this script runnable without `anchor build` and keeps `sdk:check` the single
 * drift gate on the ABI: one source, one gate.
 *
 * Three options here are contracts rather than taste:
 *
 * - `importExtension: 'ts'` — every relative specifier carries its extension.
 *   A package's relative specifiers must resolve on the CONSUMER's loader, and
 *   Node ESM and Deno both refuse to guess.
 * - `kitImportStrategy: 'rootOnly'` — the generated code imports `@solana/kit`
 *   and none of the granular `@solana/*` packages this repo does not declare.
 * - `erasableSyntax: true` — the SDK must load under Node type stripping
 *   (`erasableSyntaxOnly`), and enums, namespaces and parameter properties are
 *   not erasable.
 *
 * Generated artifacts are never hand-edited (AGENTS.md). `--check` re-renders
 * into a temporary directory and fails on any difference, so a stale commit is
 * a red build rather than a client that builds instructions for an ABI the
 * program no longer has.
 *
 * Usage:
 *   npx tsx scripts/genSdkClient.ts            # write
 *   npx tsx scripts/genSdkClient.ts --check    # verify, exit 1 on drift
 */

import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import { rootNodeFromAnchor, type AnchorIdl } from '@codama/nodes-from-anchor';
import { renderVisitor } from '@codama/renderers-js';
import { createFromRoot } from 'codama';

import idl from '../sdk/generated/idl.ts';

const CLIENT_DIR = fileURLToPath(new URL('../sdk/generated/client', import.meta.url));

async function render(into: string): Promise<void> {
  const codama = createFromRoot(rootNodeFromAnchor(idl as unknown as AnchorIdl));
  await codama.accept(
    renderVisitor(into, {
      deleteFolderBeforeRendering: true,
      erasableSyntax: true,
      formatCode: true,
      // The whole directory is the generated tree, so it needs no `src/generated`
      // nesting inside a folder that is already named `generated/client`.
      generatedFolder: '.',
      importExtension: 'ts',
      kitImportStrategy: 'rootOnly',
    }),
  );
  // The renderer also emits a stub `package.json` for a standalone client
  // repository. Inside `sdk/` it would be a second package boundary npm would
  // honour, and this tree is a directory of the SDK rather than a package.
  rmSync(join(into, 'package.json'), { force: true });
}

/** Every file under `root`, relative to it and sorted — the comparison key. */
function fileList(root: string): string[] {
  const out: string[] = [];
  const walk = (dir: string): void => {
    for (const entry of readdirSync(dir).sort()) {
      const path = join(dir, entry);
      if (statSync(path).isDirectory()) walk(path);
      else out.push(relative(root, path));
    }
  };
  walk(root);
  return out.sort();
}

async function check(): Promise<void> {
  const temporary = mkdtempSync(join(tmpdir(), 'r8-stochastic-codama-'));
  try {
    await render(temporary);
    const fresh = fileList(temporary);
    const committed = fileList(CLIENT_DIR);
    const drifted = [...new Set([...fresh, ...committed])].filter((name) => {
      if (!fresh.includes(name) || !committed.includes(name)) return true;
      return (
        readFileSync(join(temporary, name), 'utf8') !== readFileSync(join(CLIENT_DIR, name), 'utf8')
      );
    });
    if (drifted.length > 0) {
      console.error(
        `stale generated client: ${drifted.sort().join(', ')}\n` +
          'run `npm run sdk:client` and commit the result',
      );
      process.exit(1);
    }
    console.log(`generated client is current (${committed.length} files)`);
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

if (process.argv.includes('--check')) {
  await check();
} else {
  await render(CLIENT_DIR);
  console.log('wrote sdk/generated/client (from sdk/generated/idl.ts)');
}
