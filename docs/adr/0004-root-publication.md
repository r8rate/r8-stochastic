# ADR-0004 — root publication

Date: 2026-11-23. Status: **accepted** (owner decision, design session
2026-11-23).

Amends / Supersedes: none. Makes ADR-0001 points 3 and 6, and ADR-0002 point
2, concrete.

## Context

ADR-0001 has the operator publish a balance root on a timer, each replacing
the one before, and makes a root stale after a week. ADR-0002 lets the
operator publish under a pause. Three things the instruction needs were left
open: what a zero root means, whether the same root may be published again,
and what the event carries.

## Decision

1. **`publish_root(root)` is signed by the operator alone.** It replaces the
   root and sets its publication time to `Clock::unix_timestamp`.
2. **A zero root is refused.** Zero is the state before the first root; a
   root of zero would return the Vault to it.
3. **The same root may be published again**, and moves the publication time.
   It is the operator's heartbeat when nothing changed in a week.
4. **A root is refused while the current one is stale** (ADR-0001 point 6).
   A pause does not refuse it (ADR-0002 point 2).
5. **The event is `RootPublished { root, previous, published_at }`.** The
   smart contract keeps no count of roots: the server's entries are found by
   the root itself.

## Consequences

- An operator that wants the Vault to stay live must publish within every
  week, even if no balance changed.
- A tree with no entry has the root `sha256("")` (ADR-0003), which is not
  zero, so the operator can publish before the first player.

## Rejected

- **Refusing a root equal to the current one.** The operator would need a
  balance to change before every week runs out.
- **A counter of roots in `Config`.** Nothing reads it; the root identifies
  itself.
- **Accepting a zero root.** The state "no root yet" and "a root of zero"
  would be indistinguishable to a withdrawal.
