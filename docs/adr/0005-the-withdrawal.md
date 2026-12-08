# ADR-0005 — the withdrawal

Date: 2026-11-23. Status: **accepted** (owner decision, issue #5 of
2026-11-23).

Amends / Supersedes: none. Makes ADR-0001 points 4 and 5, and ADR-0002 point
2, concrete for a live root.

## Context

ADR-0001 has anyone send a player's entry with its proof, and the smart
contract pay the released total less what it has already paid that player in
that mint, to the player's associated token account. ADR-0003 fixes how the
entry is proved. What the instruction takes, where the paid total lives, the
order of its refusals and what its event carries were left open.

## Decision

1. **`withdraw(balance, released, proof, expected_root)`**, signed by anyone,
   the sender. The entry's player and mint are the accounts `player` and
   `mint`; the rest of the entry, the proof (ADR-0003 §3) and the root the
   sender built against are the arguments. No destination is an argument.
2. **The paid record** of a player in a mint is the PDA
   `["paid", player, mint]` and holds `paid: u64` alone. The first withdrawal
   creates it and the sender pays its rent. It is never closed: closing it
   would reset `paid` and let the same entry pay again.
3. **The payout is `released − paid`**, moved from the mint's Vault to the
   player's associated token account in that mint, under the listing's token
   program. That account is created idempotently, at the sender's expense,
   when it does not exist. Any other destination is refused.
4. **`paid` counts what left the Vault.** Under a transfer fee the issuer's
   cut falls on the player, as on a deposit.
5. **A listing closed to deposits does not stop a withdrawal** (ADR-0001
   point 8). An entry whose mint was never listed fails on its missing
   `Listing`, with Anchor's account-not-initialized code.
6. **The refusals, in this order**: remaining accounts;
   `RootReplaced` (`expected_root` is not the current root); `InvalidProof`;
   `Paused`, under a live root only (ADR-0002 point 2); `ReleasedBelowPaid`;
   `NothingToWithdraw` (a payout of zero).
7. **The event is `Withdrawn { player, mint, amount, paid }`**: `amount` is
   this payout, `paid` the total after it, so an indexer that missed an event
   recovers from the next.

## Consequences

- A second send of the same entry pays zero and is refused, and a later root
  with a larger `released` pays only the difference (SECURITY property 1).
- A transaction built for a replaced root fails with its own code before any
  hashing, so the sender knows to rebuild it.
- The paid record costs its rent once per player and mint, for ever.
- Anchor's `init-if-needed` feature is enabled for the two accounts a first
  withdrawal creates. Neither is closed by this smart contract, so neither can
  be reinitialised over a live value.
- The stale root of ADR-0001 point 6, which also pays the balance, is its own
  change.

## Rejected

- **A destination as an argument.** The sender, not the player, would choose
  where the money goes (SECURITY property 3).
- **Closing the paid record to return its rent.** The same entry would pay
  again.
- **`paid` as what the player received.** A transfer fee would then leave a
  gap the next withdrawal pays again.
- **No `expected_root`.** A transaction built for the previous root would
  fail as `InvalidProof`, indistinguishable from a forged entry.
