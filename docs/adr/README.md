# ADR index

> **Index.** Owns the finding aid for `docs/adr/` and the ADR template. It owns
> no decision: where a row and an ADR disagree, the ADR wins and the row is the
> bug.

An ADR records one irreversible decision: what was decided, why, and what was
rejected. ADRs are the highest normative tier of this repository and are
**never deleted**: a rejected or superseded decision stays, marked, because the
reason it was rejected is part of the record.

**A decision is the owner's.** An agent records a decision the owner has
made; it does not make one to fill this table.

## Conventions

- **File name**: four digits, then a kebab-case title:
  `0001-short-title.md`. Numbers are assigned in order and never reused.
- **First lines**: the title, then a `Date: YYYY-MM-DD. Status: …` line within
  the first eight lines. `scripts/check-agent-docs.sh` requires the `Date:`
  line.
- **One row per ADR** in the index below, added in the same change as the ADR.
  The gate fails on an ADR without a row.
- **Superseding**: the old ADR gets a banner under its title naming the ADR
  that supersedes it, and its row's Fate column says so. Its body is not
  edited.
- **A decision and its code land together**: a new hardcoded value, a new
  instruction or a changed account layout arrives with its ADR in the same
  change.

## Index

| # | Decision | Date | Fate |
| --- | --- | --- | --- |
| [0001](0001-the-balance-root-and-the-operator-trusted-before-zk.md) | the smart contract holds the Vault and pays against a balance root the operator publishes; the operator is trusted until a proof exists | 2026-11-23 | **amended by 0002, 0009** |
| [0002](0002-listing-pause-initialisation-and-the-clock.md) | a mint is admitted by r8-contracts' rules exactly; a pause does not stop root publication; only the upgrade authority initialises; the week runs on `unix_timestamp`; a deposit under a stale root is refused | 2026-11-23 | **amended by 0009** |
| [0003](0003-the-encoding-of-a-balance-root.md) | a leaf is `sha256(0x00‖player‖mint‖balance‖released)`, a node `sha256(0x01‖sorted pair)`; one tree builder, in the TypeScript SDK | 2026-11-23 | **amended by 0007** |
| [0004](0004-root-publication.md) | the operator alone publishes; a zero root is refused; the same root may be published again as a heartbeat | 2026-11-23 | **live** |
| [0005](0005-the-withdrawal.md) | anyone sends an entry, its proof and `expected_root`; `released − paid` goes to the player's associated token account; the paid record `["paid", player, mint]` is never closed | 2026-11-23 | **amended by 0007** |
| [0006](0006-the-stale-withdrawal.md) | under a stale root a withdrawal pays `(released + balance) − paid`, the sum checked (`PayoutOverflow`), and the pause does not refuse; completes ADR-0005's stale root | 2026-11-23 | **live** |
| [0007](0007-the-receiver-and-total-paid.md) | the wallet an entry belongs to is the `receiver` throughout the smart contract; `Withdrawn` is `{ receiver, mint, amount, total_paid }`; no byte changes | 2026-11-24 | **live** |
| [0008](0008-the-first-release-and-the-devnet-program-id.md) | the ids are the owner's and final; v0.1.0's devnet deploy is the first deploy (append-only from then); the SDK exports the devnet id; `security_txt` per build (r8rate.com / r8rate.dev) | 2026-11-27 | **amended by 0010** |
| [0009](0009-the-protocol-authority.md) | the administrator is renamed the protocol authority (`set_protocol_authority`, `ProtocolAuthoritySet`, `NotProtocolAuthority`); two discriminators move; v0.1.0 is recut on it | 2026-12-01 | **amended by 0010** |
| [0010](0010-sbpf-v3-and-the-tag-v0-1-1.md) | both builds are SBPF v3 (`scripts/build-program.sh`, `solana-verify build --arch v3`, image 4.3.0), checked by `check-sbpf-arch.sh`; the next tag is v0.1.1, whose devnet deploy is the first deploy (append-only from then) | 2026-12-04 | **live** |

A row links the file, states the decision in one line, and gives its date and
fate:

```text
| [NNNN](NNNN-short-title.md) | the decision in one line | YYYY-MM-DD | **live** |
```

Fate is `live`, `amended by NNNN` or `superseded — NNNN`.

## Template

```markdown
# ADR-NNNN — the decision, as a title

Date: YYYY-MM-DD. Status: **accepted** (who decided, and where).

Amends / Supersedes: none, or the ADRs this one changes.

## Context

What forced a decision: the facts, the constraint, the measurement.

## Decision

What was decided, in numbered points a reader can cite.

## Consequences

What this makes true, what it costs, and what must change in code and docs.

## Rejected

Each alternative considered and the reason it lost.
```
