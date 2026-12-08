# Verification gates

> **MUST be read before:** writing or changing a gate, an assertion, a bound or
> a sampler; asserting that something is unreachable; publishing a width.

Owned by this file. `AGENTS.md` carries the one-line form: verify numerically,
and never weaken an assertion to pass.

This program has no market math, so there is no reference implementation, no
golden vector and no replay layer to bridge. What carries over from
r8-contracts is how a gate is written. The six rules below kept the numbers
they have there; each was learned by getting it wrong in that repo, on its
engine, and is restated here without the engine.

## What every gate in this repo does

- **Verify numerically — never by reasoning alone.** A claim about a build or
  a suite comes from a run. A mismatch is a finding to report with its numbers.
- **Never weaken an assertion, widen a tolerance or change an expected value
  to make a run pass.** If the expected value was wrong, say what measurement
  showed it; `another_event_authority_is_refused` in
  `tests-svm/tests/negative_space.rs` records one such correction.
- **A reject is asserted by its exact code, and by what it left alone.**
  `expect_rejected` in `tests-svm/src/perturb.rs` takes the code and the
  accounts to watch, and fails if any of them moved. "It failed" is not an
  assertion: a transaction can fail for a reason the case never intended.
- **A code is read from the enum, never retyped.** `program_code` and
  `anchor_code` in `tests-svm/src/client.rs`.
- **A suite that should state a test total reds when none is found**
  (`scripts/gate.sh`). Green commands and no count is not a pass.

## Six rules — apply them to every new gate

1. **Gate the logic, not the operating point.** A bound that changes value when
   a constant changes while the logic does not is the wrong bound. Assert the
   relation (rent-exempt for its length, equal to the sum of its parts), not
   today's figure.
2. **A test that samples must assert its own coverage**, and a healthy marginal
   distribution is not coverage. Two failures measured in r8-contracts: a naive
   sampler that never reached one branch of the code under test, in 100 % of
   draws; and `below(n) = lcg.next() % n`, which reads the LOW bits of a
   power-of-two-modulus LCG, whose low `k` bits have period `2^k`, so
   `below(2)` strictly alternated while looking balanced at 49.5 %. Draw small
   ranges from the HIGH bits, and count the branches a sampler hits.
3. **No derived number is hardcoded.** Compute it from its source: a size from
   the struct, a rent from the SVM, a code from the enum. Nor is a derived
   number restated in a comment; the comment states the fact and names the gate
   that pins the figure. The one exception is a freeze test, whose literal is
   the point (`config_len_and_field_order` in `programs/r8-stochastic/src/state.rs`).
4. **A reachability claim states the units it compares, and the parameter
   value at which it holds.** In r8-contracts a claim of the form "X is
   unreachable because Y exceeds `u64::MAX`" compared two numbers in different
   units; both were right, the claim was false at one admitted decimals value,
   and it was copied into three more documents. Here the first candidates are
   USDC atoms against whole USDC, and a per-round amount against a lifetime
   total.
5. **A bound on one operation is not a bound on a sequence of them** — and the
   bound that actually binds is often somewhere else. Before writing
   "unreachable", ask what N operations do, and name the quantity that runs out
   first. A true conclusion resting on a wrong mechanism is worse than a false
   one: it survives review and dies silently when the mechanism changes.
6. **A width needs a domain, a sign, and — if it feeds a compare — the width of
   the compare's widest operand.** A sum of `u64` balances is not a `u64` until
   something bounds it.
