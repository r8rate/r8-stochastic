# ADR-0001 — the balance root, and the operator trusted before ZK

Date: 2026-11-23. Status: **accepted** (owner decision, design session
2026-11-23). Nothing is implemented yet.

Amends / Supersedes: none.

## Context

The server runs every table, round, tick and request, with the
market-maker math (variant B2 of the Solana architecture report of
2026-11-23). The chain holds the money and nothing else.

Three facts shaped the design:

- A player's stake in a running round is known only to the server. The chain
  cannot tell money that is free from money that is staked.
- The rules of a round are still changing. A smart contract that knows them
  is upgraded with every change.
- A proof of the server's computation (Groth16) comes later. Until then
  someone's word is trusted, and the owner chose whose.

## Decision

1. **The smart contract knows no table, round, tick or request.** It takes
   deposits, takes balance roots from the operator, and pays withdrawals.
2. **One balance root covers every listed mint.** An entry is one player in
   one mint and carries two amounts: the balance, and the total ever released
   to that player. The tree is built on sha256.
3. **The operator publishes a balance root on a timer, not per round.** A new
   root replaces the one before it. The smart contract pays against the
   latest root only.
4. **A withdrawal has one path.** Anyone sends a player's entry with its
   proof. The smart contract pays the released total less what it has already
   paid that player in that mint, to the player's associated token account.
   No destination is an argument.
5. **The smart contract records, per player and mint, the total it has
   paid.** The record is created by the first withdrawal; the sender of that
   transaction pays its rent and the rent of the token account.
6. **A stale root also pays the balance.** A root older than one week is
   stale: a withdrawal then pays the balance as well, and no new root is
   accepted. The week is a constant in code. Before the first root it runs
   from initialisation. No instruction switches this on.
7. **Anyone deposits for any player.** The event carries the amount the Vault
   received. The smart contract keeps no deposit record per player.
8. **The administrator lists each mint**, under either token program. A
   Token-2022 mint is admitted by the rules r8-contracts applies to its quote
   mints: no transfer hook, no permanent delegate, and the issuer's transfer
   fee falls on the player. A listing can close to deposits, never to
   withdrawals.
9. **Two roles.** The operator publishes balance roots and does nothing
   else. The administrator, a Squads multisig, lists mints, names the
   operator, pauses, and holds the upgrade authority. Each is replaced in one
   step, signed by the sitting administrator.
10. **A pause stops deposits, root publication and withdrawals under a live
    root.** It stops neither the week of point 6 nor a withdrawal under a
    stale root.
11. **The platform's fee is an ordinary entry**, withdrawn as a player's is.

## Consequences

What this makes true:

- A change to the rules of a round needs no upgrade.
- The cost on chain does not grow with players, rounds or tables.
- The proof arrives as one check added to root publication. Deposits and
  withdrawals do not change.

Risks the owner accepted:

- **The operator key controls the whole Vault.** A forged root pays out in
  the block it is published in.
- **Point 6 protects a player only while the entries are readable without
  the server.** Where the server publishes them is not fixed here.
- **A deposit made after the last root is stuck if the server stops.** Only
  an upgrade recovers it.
- **A week without a root ends the Vault.** Recovery is an upgrade, or a new
  Vault and a migration.
- A withdrawal waits for the next root, and a transaction built for the
  previous root is rejected and sent again.

Left out of the first version, each addable by upgrade:

- verification of players' request signatures on chain;
- the Groth16 proof;
- a withdrawal the operator cannot refuse while it runs;
- a limit on outflow per period;
- a check of the debt a root states against what the Vault holds;
- the refund of a deposit made after the last root;
- a running hash of deposits, for the proof to bind to;
- the CPI into the parent market.

The placeholder instruction `initialize_config` is replaced when the first
real instruction lands.

## Rejected

- **A balance account per player on chain, settled per round, with a debit
  bound by the player's signature.** It would cap a stolen operator key at the
  stakes players signed in open rounds. The owner chose the operator's word
  for the whole Vault and the smaller smart contract.
- **A payout root per round, claimed by each player.** One claim transaction
  per player per round, and a debit has no clean form.
- **Payouts signed by the operator, with the proof kept for a stale root.**
  A path used only in an emergency fails unnoticed, and the proof would later
  force the daily path to be rebuilt.
- **A root per mint with the debt check.** Publishing one root is simpler;
  the check would need every mint's token account in the transaction.
- **Paying against every root ever published.** A wrong root would then never
  lapse, and the store grows without end. The roots stay readable in the
  events.
- **A guardian key with a delay before a root takes effect.** Without the
  delay a pause comes too late; with it every withdrawal waits.
- **A transaction that switches the stale state on.** The age of the root
  says the same thing.
- **A week the administrator can set.** A constant changes only by an
  upgrade, which is public.
- **A hash of the published entries beside the root.** The root already
  commits to them.
- **A two-step change of administrator.** r8-contracts ADR-0042: control
  changes by rotating the multisig's members, the address does not move, and
  Squads already shows the exact instruction before it is approved.
- **The LS-LMSR math on chain** (variants A and B1 of the report). It needs
  integer `exp` and `ln`, pagination and a per-tick transaction, for rules
  that are not final.
