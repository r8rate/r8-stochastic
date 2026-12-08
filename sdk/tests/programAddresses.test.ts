/**
 * The SDK's two program ids against `Anchor.toml`. tests-svm holds
 * `Anchor.toml` to `declare_id!`, and release.yml holds its devnet id to the
 * devnet IDL, so this pins the exports to the two builds transitively.
 */

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import {
  R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS,
  R8_STOCHASTIC_PROGRAM_ADDRESS,
} from '../index.ts';

const ANCHOR_TOML = resolve(dirname(fileURLToPath(import.meta.url)), '../../Anchor.toml');

/** `r8_stochastic` under `[programs.<cluster>]`, as tests-svm's `anchor_toml_id` reads it. */
function anchorTomlId(cluster: string): string {
  const header = `[programs.${cluster}]`;
  const toml = readFileSync(ANCHOR_TOML, 'utf8');
  const at = toml.indexOf(header);
  if (at < 0) throw new Error(`Anchor.toml has no ${header}`);
  const lines = toml.slice(at + header.length).split('\n');
  for (const line of lines.slice(1)) {
    if (line.startsWith('[')) break;
    if (line.startsWith('r8_stochastic = ')) {
      return line.slice('r8_stochastic = '.length).trim().replaceAll('"', '');
    }
  }
  throw new Error(`${header} names no r8_stochastic`);
}

describe('program addresses', () => {
  it('the devnet export is the Anchor.toml devnet id', () => {
    expect(R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS).toBe(anchorTomlId('devnet'));
  });

  it('the generated default is the Anchor.toml mainnet id', () => {
    expect(R8_STOCHASTIC_PROGRAM_ADDRESS).toBe(anchorTomlId('mainnet'));
  });

  it('the two differ', () => {
    expect(R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS).not.toBe(R8_STOCHASTIC_PROGRAM_ADDRESS);
  });
});
