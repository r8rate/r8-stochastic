/**
 * The balance tree against the golden vectors of ADR-0003
 * (`programs/r8-stochastic/vectors/balance-root.json`), computed by an independent
 * implementation (`gen.py`, Python's hashlib). The program's proof check is
 * held to the same file by `tests-svm/tests/balance_root.rs`.
 */

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

import { getAddressDecoder, getAddressEncoder, type Address } from '@solana/kit';
import { describe, expect, it } from 'vitest';

import {
  buildBalanceTree,
  entryLeaf,
  innerNode,
  verifyProof,
  type BalanceEntry,
} from '../balanceTree.ts';

type RawEntry = {
  receiver: string;
  mint: string;
  balance: string;
  released: string;
  leaf: string;
  proof: string[];
};
type RawVectors = {
  cases: { name: string; root: string; entries: RawEntry[] }[];
  inner_node_as_leaf: { case: string; inner_node: string; proof: string[] };
};

const raw: RawVectors = JSON.parse(
  readFileSync(new URL('../../programs/r8-stochastic/vectors/balance-root.json', import.meta.url), 'utf8'),
);

const bytes = (hex: string) => new Uint8Array(Buffer.from(hex, 'hex'));
const address = (hex: string): Address => getAddressDecoder().decode(bytes(hex));
const flipped = (b: Uint8Array) => {
  const out = new Uint8Array(b);
  out[0]! ^= 1;
  return out;
};

const flippedAddress = (a: Address) =>
  getAddressDecoder().decode(flipped(new Uint8Array(getAddressEncoder().encode(a))));
const compare = (a: Uint8Array, b: Uint8Array) => Buffer.compare(a, b);

const cases = raw.cases.map((c) => ({
  name: c.name,
  root: bytes(c.root),
  entries: c.entries.map((e) => ({
    entry: {
      receiver: address(e.receiver),
      mint: address(e.mint),
      balance: BigInt(e.balance),
      released: BigInt(e.released),
    } satisfies BalanceEntry,
    leaf: bytes(e.leaf),
    proof: e.proof.map(bytes),
  })),
}));

/** The number of entries the file holds, counted on the raw JSON. */
const entriesInFile = raw.cases.reduce((sum, c) => sum + c.entries.length, 0);

describe('balance tree — golden vectors', () => {
  it('encodes every entry to its leaf, and every proof proves', () => {
    let checked = 0;
    for (const c of cases) {
      for (const { entry, leaf, proof } of c.entries) {
        expect(entryLeaf(entry), `${c.name}: leaf`).toEqual(leaf);
        expect(verifyProof(leaf, proof, c.root), `${c.name}: proof`).toBe(true);
        checked++;
      }
    }
    console.log(`balance tree vectors: ${checked} entries checked`);
    expect(checked).toBeGreaterThan(0);
    expect(checked).toBe(entriesInFile);
  });

  it('builds the root and the proof of every entry, in any input order', () => {
    let checked = 0;
    for (const c of cases) {
      const entries = c.entries.map((e) => e.entry);
      const tree = buildBalanceTree(entries);
      expect(tree.root, `${c.name}: root`).toEqual(c.root);
      expect(buildBalanceTree([...entries].reverse()).root, `${c.name}: reversed`).toEqual(c.root);
      for (const { entry, proof } of c.entries) {
        expect(tree.proof(entry.receiver, entry.mint), `${c.name}: proof`).toEqual(proof);
        checked++;
      }
    }
    expect(checked).toBe(entriesInFile);
  });

  it('gives sha256("") as the root of no entry', () => {
    const empty = new Uint8Array(createHash('sha256').update(new Uint8Array()).digest());
    expect(buildBalanceTree([]).root).toEqual(empty);
    expect(cases.find((c) => c.name === 'empty')!.root).toEqual(empty);
  });
});

describe('balance tree — what does not prove', () => {
  it('a flipped field, sibling, dropped sibling or another root', () => {
    let checked = 0;
    for (const c of cases) {
      for (const { entry, proof } of c.entries) {
        const tampered: [string, BalanceEntry][] = [
          ['receiver', { ...entry, receiver: flippedAddress(entry.receiver) }],
          ['mint', { ...entry, mint: flippedAddress(entry.mint) }],
          ['balance', { ...entry, balance: entry.balance ^ 1n }],
          ['released', { ...entry, released: entry.released ^ 1n }],
        ];
        for (const [field, t] of tampered) {
          expect(verifyProof(entryLeaf(t), proof, c.root), `${c.name}: ${field}`).toBe(false);
        }

        const leaf = entryLeaf(entry);
        proof.forEach((_, k) => {
          const p = proof.map((s, j) => (j === k ? flipped(s) : s));
          expect(verifyProof(leaf, p, c.root), `${c.name}: proof[${k}]`).toBe(false);
        });
        if (proof.length > 0) {
          expect(verifyProof(leaf, proof.slice(0, -1), c.root), `${c.name}: dropped`).toBe(false);
        }
        for (const other of cases.filter((o) => o.name !== c.name)) {
          expect(other.root, `${other.name} and ${c.name} share a root`).not.toEqual(c.root);
          expect(verifyProof(leaf, proof, other.root), `${c.name}: root of ${other.name}`).toBe(false);
        }
        checked++;
      }
    }
    expect(checked).toBe(entriesInFile);
  });

  it("an entry with another entry's proof", () => {
    let pairs = 0;
    for (const c of cases) {
      c.entries.forEach((a, i) =>
        c.entries.forEach((b, j) => {
          if (i === j) return;
          expect(verifyProof(entryLeaf(a.entry), b.proof, c.root), `${c.name}: ${i} with ${j}`).toBe(false);
          pairs++;
        }),
      );
    }
    expect(pairs).toBeGreaterThan(0);
  });

  it('an inner node presented as an entry (SECURITY property 2)', () => {
    const negative = raw.inner_node_as_leaf;
    const inner = bytes(negative.inner_node);
    const proof = negative.proof.map(bytes);
    const c = cases.find((x) => x.name === negative.case)!;

    // As a raw hash path, the inner node proves.
    expect(verifyProof(inner, proof, c.root)).toBe(true);

    // Its children are the two smallest leaves of the case.
    const [lo, hi] = c.entries.map((e) => e.leaf).sort(compare);
    expect(innerNode(lo!, hi!)).toEqual(inner);

    // An entry built from those children does not encode to it, nor prove.
    const decoder = getAddressDecoder();
    const leaf = entryLeaf({ receiver: decoder.decode(lo!), mint: decoder.decode(hi!), balance: 0n, released: 0n });
    expect(leaf).not.toEqual(inner);
    expect(verifyProof(leaf, proof, c.root)).toBe(false);
  });

  it('no entry against the root of no entry', () => {
    const empty = cases.find((c) => c.name === 'empty')!;
    let checked = 0;
    for (const c of cases.filter((x) => x.name !== 'empty')) {
      for (const { entry, proof } of c.entries) {
        expect(verifyProof(entryLeaf(entry), proof, empty.root)).toBe(false);
        expect(verifyProof(entryLeaf(entry), [], empty.root)).toBe(false);
        checked++;
      }
    }
    expect(checked).toBe(entriesInFile);
  });
});

describe('buildBalanceTree — what it refuses', () => {
  const entry = cases.find((c) => c.name === 'three')!.entries[0]!.entry;

  it('a second entry for one (receiver, mint)', () => {
    expect(() => buildBalanceTree([entry, { ...entry, balance: entry.balance + 1n }])).toThrow(/duplicate/);
  });

  it('an amount outside 0..=2^64-1', () => {
    for (const bad of [-1n, 2n ** 64n]) {
      expect(() => buildBalanceTree([{ ...entry, balance: bad }])).toThrow(RangeError);
      expect(() => buildBalanceTree([{ ...entry, released: bad }])).toThrow(RangeError);
    }
    expect(() => buildBalanceTree([{ ...entry, balance: 2n ** 64n - 1n, released: 0n }])).not.toThrow();
  });

  it('the proof of an absent entry', () => {
    const tree = buildBalanceTree([entry]);
    expect(() => tree.proof(entry.mint, entry.receiver)).toThrow(/no entry/);
  });
});
