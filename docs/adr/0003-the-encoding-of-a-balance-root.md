# ADR-0003 — the encoding of a balance root

Date: 2026-11-23. Status: **accepted** (owner decision, design session
2026-11-23).

Amends / Supersedes: none. Makes ADR-0001 point 2 concrete.

## Context

ADR-0001 point 2 fixes what an entry carries (one player in one mint, the
balance and the total ever released) and that the tree is built on sha256. A
withdrawal proves one entry against the latest root, so the smart contract
and the server must hash an entry and its path the same way, byte for
byte. The server is TypeScript.

## Decision

1. **A leaf is** `sha256(0x00 ‖ player ‖ mint ‖ balance ‖ released)`:
   `player` is the player's wallet and `mint` the listed mint, 32 bytes each;
   `balance` and `released` are `u64`, little-endian. 81 bytes are hashed.
2. **An inner node is** `sha256(0x01 ‖ min(a, b) ‖ max(a, b))`, the two
   children compared as bytes. The pair is sorted, so a proof is a list of
   siblings and carries no index.
3. **A proof is checked** by folding the entry's leaf with each sibling in
   order, as in point 2, and comparing the result with the root. The smart
   contract takes the entry's fields and computes the leaf itself; it never
   takes a leaf hash.
4. **The tree is built** from the leaves sorted by their bytes, level by
   level: adjacent pairs are hashed as in point 2, and an unpaired last node
   moves up unchanged. The root of a tree with no entry is `sha256("")`. One
   (player, mint) appears at most once; the builder refuses a second.
5. **The smart contract sets no limit on a proof's length.** The size of a
   transaction bounds it.
6. **One builder, in the TypeScript SDK**, which the server imports. A file of
   golden vectors, computed by an independent implementation, is checked by
   both the smart contract's proof check and the builder.

## Consequences

- The `0x00` and `0x01` prefixes, and the different lengths hashed (81 and 65
  bytes), make an inner node unprovable as an entry: that would need a sha256
  collision (SECURITY property 2).
- A root with two entries for one (player, mint) is the operator's word, like
  every other root: the smart contract pays whichever entry it is sent, and
  under a stale root a player sends the larger. The builder refuses it; the
  smart contract cannot tell.
- Point 4 binds only the builder. Any tree whose nodes follow point 2 verifies
  on chain; point 4 is what makes the server's root and the SDK's agree.

## Rejected

- **An index in the proof** (unsorted pairs). Two more bytes per level, and
  one more thing to get wrong; sorting pairs costs nothing.
- **No domain prefixes.** A 64-byte inner node could then be presented as a
  leaf.
- **keccak256.** ADR-0001 point 2 chose sha256; both are a syscall on Solana.
- **A uniqueness proof per (player, mint)** (a sorted tree with neighbour
  proofs). It would make a duplicate entry unprovable at the cost of a second
  path per withdrawal; the operator is trusted for the root as a whole.
- **OpenZeppelin's array layout of the tree.** It does not move an unpaired
  node up, and it has no root for zero entries; the level-by-level rule is
  simpler to state and to reproduce.
