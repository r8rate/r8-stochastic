# ADR-0006 — the stale withdrawal

Date: 2026-11-23. Status: **accepted** (owner decision, issue #6 of
2026-11-23).

Amends / Supersedes: none. Makes ADR-0001 points 6 and 10 concrete for a
withdrawal, and completes the stale root ADR-0005 left as its own change.

## Context

ADR-0001 has a stale root pay the balance as well, and a pause not stop a
withdrawal under it. ADR-0005 built the withdrawal under a live root and left
the stale payout out. How the balance enters the payout, what an overflow of
it does and where its refusals sit were left open.

## Decision

1. **Under a stale root the payout is `(released + balance) − paid`.**
   `released + balance` is a checked add; under a live root the payout stays
   `released − paid` (ADR-0005 §3).
2. **An overflow of `released + balance` is refused** with the new error
   `PayoutOverflow`, appended last.
3. **Under a stale root the total takes `released`'s place in the
   refusals**: a total below `paid` is `ReleasedBelowPaid`, a total equal to
   it `NothingToWithdraw`. `paid` after the withdrawal is the total.
4. **The pause refuses under a live root only**, as ADR-0005 §6 has it. The
   order of ADR-0005 §6 is otherwise unchanged; `PayoutOverflow` sits where
   the total is computed, after `Paused` and before `ReleasedBelowPaid`.
5. **Staleness is ADR-0002 §4's**: exactly `published_at + 7 * 86_400`
   seconds is live, one second more is stale. The withdrawal uses the same
   definition as the deposit and root publication, not a second one.

## Consequences

- After the week a player leaves with everything they have, without the
  server and through a pause.
- A player who withdrew under the live root receives exactly their balance
  under the same root once stale, and nothing after.
- No root follows a stale one and no instruction restarts the week
  (SECURITY.md property 5), so a stale payout is final.
- ADR-0005's "the stale root … is its own change" is done here.

## Rejected

None recorded with the owner's decision.
