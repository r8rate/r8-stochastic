/**
 * The balance tree (ADR-0003): the one builder of a balance root, which the
 * server imports. The program's proof check
 * (`programs/r8-stochastic/src/balance_root.rs`) hashes the same way, byte for
 * byte; both are checked against `programs/r8-stochastic/vectors/balance-root.json`.
 *
 * Runs in Node and in the browser (SHA-256 is `@noble/hashes`, pure JS and
 * synchronous), and is re-exported from `sdk/index.ts`.
 */

import { sha256 as nobleSha256 } from '@noble/hashes/sha2.js';
import { getAddressEncoder, type Address } from '@solana/kit';

/** One receiver's balance in one mint, and the total ever released to them. */
export type BalanceEntry = {
  receiver: Address;
  mint: Address;
  balance: bigint;
  released: bigint;
};

const U64_MAX = 2n ** 64n - 1n;

function sha256(...parts: Uint8Array[]): Uint8Array {
  const hash = nobleSha256.create();
  for (const part of parts) hash.update(part);
  return hash.digest();
}

function u64Le(value: bigint): Uint8Array {
  if (value < 0n || value > U64_MAX) {
    throw new RangeError(`amount ${value} is outside 0..=2^64-1`);
  }
  const bytes = new Uint8Array(8);
  new DataView(bytes.buffer).setBigUint64(0, value, true);
  return bytes;
}

function compareBytes(a: Uint8Array, b: Uint8Array): number {
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    if (a[i] !== b[i]) return a[i]! - b[i]!;
  }
  return a.length - b.length;
}

function equalBytes(a: Uint8Array, b: Uint8Array): boolean {
  return compareBytes(a, b) === 0;
}

/** `sha256(0x00 ‖ receiver ‖ mint ‖ balance LE ‖ released LE)` — 81 bytes. */
export function entryLeaf(entry: BalanceEntry): Uint8Array {
  const address = getAddressEncoder();
  return sha256(
    new Uint8Array([0x00]),
    new Uint8Array(address.encode(entry.receiver)),
    new Uint8Array(address.encode(entry.mint)),
    u64Le(entry.balance),
    u64Le(entry.released),
  );
}

/** `sha256(0x01 ‖ min(a, b) ‖ max(a, b))`, the children compared as bytes. */
export function innerNode(a: Uint8Array, b: Uint8Array): Uint8Array {
  const [lo, hi] = compareBytes(a, b) <= 0 ? [a, b] : [b, a];
  return sha256(new Uint8Array([0x01]), lo, hi);
}

/** Folds `leaf` with each sibling of `proof` in order and compares with `root`. */
export function verifyProof(leaf: Uint8Array, proof: Uint8Array[], root: Uint8Array): boolean {
  return equalBytes(
    proof.reduce((node, sibling) => innerNode(node, sibling), leaf),
    root,
  );
}

/**
 * Builds the tree: leaves sorted by their bytes, adjacent pairs hashed level
 * by level, an unpaired last node moved up unchanged. Zero entries give
 * `sha256("")`. Throws on a second entry for one (receiver, mint) and on an
 * amount outside `0..=2^64-1`.
 */
export function buildBalanceTree(entries: BalanceEntry[]): {
  root: Uint8Array;
  proof(receiver: Address, mint: Address): Uint8Array[];
} {
  const leafOf = new Map<string, Uint8Array>();
  for (const entry of entries) {
    const key = `${entry.receiver}:${entry.mint}`;
    if (leafOf.has(key)) {
      throw new Error(`duplicate entry for receiver ${entry.receiver} in mint ${entry.mint}`);
    }
    leafOf.set(key, entryLeaf(entry));
  }

  const levels: Uint8Array[][] = [[...leafOf.values()].sort(compareBytes)];
  for (let level = levels[0]!; level.length > 1; level = levels[levels.length - 1]!) {
    const next: Uint8Array[] = [];
    for (let i = 0; i + 1 < level.length; i += 2) next.push(innerNode(level[i]!, level[i + 1]!));
    if (level.length % 2 === 1) next.push(level[level.length - 1]!);
    levels.push(next);
  }
  const root = levels[levels.length - 1]![0] ?? sha256();

  return {
    root,
    proof(receiver, mint) {
      const leaf = leafOf.get(`${receiver}:${mint}`);
      if (leaf === undefined) {
        throw new Error(`no entry for receiver ${receiver} in mint ${mint}`);
      }
      let index = levels[0]!.findIndex((l) => equalBytes(l, leaf));
      const proof: Uint8Array[] = [];
      for (const level of levels.slice(0, -1)) {
        const sibling = level[index ^ 1];
        if (sibling !== undefined) proof.push(sibling);
        index >>= 1;
      }
      return proof;
    },
  };
}
