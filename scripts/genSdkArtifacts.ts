/**
 * Generate the SDK's embedded data module, so that `sdk/` is a folder a
 * consumer can copy or install WITHOUT rewriting it.
 *
 * The IDL is embedded as a TypeScript value rather than read from
 * `target/idl/r8_stochastic.json` at import time: that file is a gitignored build
 * artifact OUTSIDE the package, and a module that reads the filesystem at load
 * does not run in a browser.
 *
 * The emitted form is a TypeScript module, not a JSON import attribute. The
 * attribute (`with { type: 'json' }`) needs `module: esnext | nodenext |
 * preserve` and a bundler that parses attributes — conditions on the CONSUMER.
 * A plain `export default` object literal asks for nothing.
 *
 * Generated artifacts are never hand-edited (AGENTS.md). `--check` recomputes
 * the module and fails on drift, so a stale commit is a red build rather than
 * a client built against an IDL the program no longer has.
 *
 * Usage:
 *   npx tsx scripts/genSdkArtifacts.ts            # write
 *   npx tsx scripts/genSdkArtifacts.ts --check    # verify, exit 1 on drift
 */

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = fileURLToPath(new URL('../', import.meta.url));

interface Artifact {
  /** Repo-relative source. */
  source: string;
  /** Repo-relative destination. */
  target: string;
  /** Named in the generated banner so a reader knows what to re-run. */
  what: string;
}

const ARTIFACTS: Artifact[] = [
  {
    source: 'target/idl/r8_stochastic.json',
    target: 'sdk/generated/idl.ts',
    what: 'the Anchor IDL of the program, as a runtime value',
  },
];

function banner(artifact: Artifact): string {
  return [
    '/**',
    ` * GENERATED — do not edit. Run \`npm run sdk:generate\`.`,
    ` *`,
    ` * ${artifact.what}, embedded so the SDK reads no file at import time.`,
    ` * Source: \`${artifact.source}\`.`,
    ' */',
    '',
  ].join('\n');
}

function render(artifact: Artifact, raw: string): string {
  return `${banner(artifact)}export default ${JSON.stringify(JSON.parse(raw), null, 2)} as const;\n`;
}

function main(): void {
  const check = process.argv.includes('--check');
  const drifted: string[] = [];

  for (const artifact of ARTIFACTS) {
    const sourcePath = new URL(artifact.source, `file://${REPO_ROOT}`);
    let raw: string;
    try {
      raw = readFileSync(sourcePath, 'utf8');
    } catch {
      throw new Error(
        `${artifact.source} is missing. \`target/\` holds build artifacts: run \`scripts/build-program.sh\` first.`,
      );
    }
    const rendered = render(artifact, raw);
    const targetPath = new URL(artifact.target, `file://${REPO_ROOT}`);

    if (check) {
      let current: string | null = null;
      try {
        current = readFileSync(targetPath, 'utf8');
      } catch {
        current = null;
      }
      if (current !== rendered) drifted.push(artifact.target);
      continue;
    }

    mkdirSync(new URL('.', targetPath), { recursive: true });
    writeFileSync(targetPath, rendered);
    console.log(`wrote ${artifact.target} (from ${artifact.source})`);
  }

  if (drifted.length > 0) {
    console.error(
      `stale generated SDK artifacts: ${drifted.join(', ')}\nrun \`npm run sdk:generate\` and commit the result`,
    );
    process.exit(1);
  }
  if (check) console.log('generated SDK artifacts are current');
}

main();
