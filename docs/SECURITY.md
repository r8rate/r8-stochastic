# SECURITY.md — threats, and where each stands

> **Normative.** Owns the threat list of the smart contract: what the
> implementation must hold, what the owner accepted, and what is still open.
> The decisions themselves live in `docs/adr/`; this file points at them and
> restates none.

## Reporting a vulnerability

The `security.txt` block (`programs/r8-stochastic/src/security.rs`) carries the
owner's values (ADR-0008): the default build names r8rate.com
(`security@r8rate.com`), the `--features devnet` build r8rate.dev
(`security@r8rate.dev`). The release workflow refuses a tagged release while a
`PLACEHOLDER_` value survives.

## What the implementation must hold

Each line is a property of the design of ADR-0001 and ADR-0002, and a test
the hostile battery owes. A line that cannot be tested as written is a finding.

1. **A withdrawal pays an entry once.** Sending the same entry and proof again
   pays zero and changes nothing.
2. **An entry proves against the latest root only**, as itself: one receiver's
   entry does not pass as another's, one mint's as another's, and an inner
   node of the tree does not pass as an entry.
3. **Money leaves the Vault to one place**: the associated token account of
   the entry's receiver, in the entry's mint.
4. **A role signs only its own instructions.** The operator publishes roots;
   the protocol authority does everything else; neither key stands in for the
   other.
5. **A stale root is final.** No root is accepted after it, a pause does not
   stop a withdrawal under it, and the week cannot be reset.
6. **A deposit credits what the Vault received**, measured on the Vault's own
   balance, under either token program.
7. **A listed mint is refused when it can stop the Vault paying by
   itself**: NonTransferable, a transfer hook naming a program, a default
   account state other than Initialized, a pausable config that is paused
   (ADR-0002 §1).

## Accepted

The owner accepted the risks under **Consequences** in ADR-0001 and
ADR-0002. Three shape every review:

- The operator key is custody of the whole Vault until a proof exists. A
  finding of the form "the operator can take X" is the accepted design, not a
  bug; "someone other than the operator can" is a bug.
- Nothing checks a root against the Vault. A root that owes more than the
  Vault holds pays whoever withdraws first.
- The issuer of a listed mint with a permanent delegate or a freeze
  authority can take or freeze that mint's part of the Vault (ADR-0002).
  Listing such a mint is the protocol authority's review of its issuer.
- A root with two entries for one receiver in one mint pays whichever is sent
  (ADR-0003). It is the operator's word, as the whole root is.

## Deferred

ADR-0001 lists what the first version leaves out. Each returns as its own ADR.
Two carry threat questions that nothing here answers yet:

- **The Groth16 proof.** Which statement a valid proof establishes and what
  stays the operator's word; who generates the verifying key and whether it
  can change; which public inputs bind the proof to this Vault's state; what
  verification costs in compute units.
- **The CPI into the parent market.** Which instruction is called, with which
  signer, and whose money moves; what this smart contract assumes about a
  program that can be upgraded; whether the call can re-enter.

## Open

Questions the first version must answer before it holds money:

- **Where the entries of a root are published**, and what a receiver does when
  they are withheld. ADR-0001 leaves this to the server, and the stale root
  protects nobody without it.
- **The operator key**: who holds it, how it is rotated, and what a root
  published by the outgoing key means.
- **What a validator can do to the clock that measures the week**
  (`Clock::unix_timestamp`, ADR-0002 §4).
- **The exact list of Token-2022 extensions admitted.**

Answered, no longer open: what separates an entry from an inner node is
ADR-0003. How long a proof may be inside one transaction is measured and
gated: at most 18 levels in a legacy message, 24 with the mint's shared
lookup table, 27 with a lookup table for the receiver
(`tests-svm/tests/withdraw_limits.rs`,
`the_maximum_depth_fits_and_one_more_does_not`); the sizes and the compute
units are in `docs/agents/cu-rules.md` §Recorded figures.

## What carries over from r8-contracts

r8-contracts has no operator, no off-chain balance, no Merkle proof and no
proof verification, so nothing above is covered there. What does carry over is
the account-validation discipline — owner, signer and address checks, PDA
derivation, refusing undeclared accounts — in
`docs/solana/security-checklist.md`, which is non-normative here, and the
admission of Token-2022 quote mints, in r8-contracts' own source.
