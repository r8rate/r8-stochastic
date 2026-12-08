# ADR-0002 — the listing, the pause, initialisation and the clock

Date: 2026-11-23. Status: **accepted** (owner decision, design session
2026-11-23).

Amends / Supersedes: amends ADR-0001 points 8 and 10.

## Context

ADR-0001 left four things the first instructions need, and two of its points
do not hold as written:

- **Point 8** admits a Token-2022 mint "by the rules r8-contracts applies",
  then names a rule r8-contracts does not apply: r8-contracts admits a
  permanent delegate and leaves it to its authority's review
  (r8-contracts ADR-0052 §2, `quote_admission.rs`).
- **Point 10** stops root publication under a pause. The recovery from a
  stolen operator key is then a race: the administrator pauses and replaces
  the operator, but the new operator can publish an honest root only after
  the pause is lifted, and until it does the forged root pays again.
- Who may initialise the smart contract, which clock measures the week,
  what a deposit under a stale root does, and whether a role may be the zero
  key, are not decided.

## Decision

1. **A mint is admitted by r8-contracts' rules exactly** (amends ADR-0001
   point 8). A Token-2022 mint is refused when it carries any of:
   NonTransferable; a transfer hook naming a program; a default account
   state other than Initialized; a pausable config that is paused. Every
   other extension, a permanent delegate and a freeze authority included,
   is the administrator's review of that mint. A classic mint is admitted.
2. **A pause stops deposits and withdrawals under a live root, and nothing
   else** (amends ADR-0001 point 10). The operator publishes under a pause.
   The recovery from a stolen operator key is: pause, replace the operator,
   the new operator publishes, unpause.
3. **Only the program's upgrade authority initialises**, read from the
   program's `ProgramData`, once. Initialisation names the administrator and
   the operator, and the week of ADR-0001 point 6 runs from it until the
   first root.
4. **The week is measured on `Clock::unix_timestamp`**: a root is stale when
   more than `7 * 86_400` seconds have passed since it was published.
5. **A deposit under a stale root is refused.** No root follows a stale one,
   so the deposit could never be released.
6. **No role is the zero key.** `initialize_config`, `set_administrator` and
   `set_operator` refuse `Pubkey::default()`: an administrator set to it
   could never be replaced, and the Vault would have no one to list, pause
   or name an operator.

## Consequences

- The issuer of a mint with a permanent delegate or a freeze authority can
  take or freeze that mint's part of the Vault. Each mint's part sits in its
  own token account, so the loss stops at that mint.
- A paused Vault still accepts roots, so a pause no longer stops a stolen
  operator key from resetting the week. It cannot make it pay: withdrawals
  under a live root are stopped.
- The operator must publish the first root within a week of
  initialisation, or the Vault is stale from the start. Initialise only when
  the server is ready to publish.
- `docs/SECURITY.md` property 7 narrows to the four refusals, and its
  Accepted section names the issuer.

## Rejected

- **Admission as ADR-0001 point 8 wrote it** (also refusing a permanent
  delegate). The owner chose r8-contracts' rules unchanged: one admission
  rule across both programs, with the risk of each mint on the
  administrator's review.
- **Replacing the operator voids the live root.** It closes the same race,
  but adds a state where no root pays, and the week would need a rule for
  it.
- **Accepting the race.** A forged root would pay between unpause and the
  honest root.
- **Anyone initialises, first come.** The first caller would name the
  administrator.
- **Slots for the week.** Slot time drifts with the cluster; the timestamp
  is the validators' stake-weighted estimate of wall time.
- **Accepting a deposit under a stale root.** It would be stuck: only an
  upgrade could release it.
