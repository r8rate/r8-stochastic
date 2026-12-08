# ADR-0007 — the receiver, and `total_paid` in `Withdrawn`

Date: 2026-11-24. Status: **accepted** (owner decision, session of
2026-11-24).

Amends / Supersedes: amends ADR-0003 point 1 and ADR-0005 points 1, 2 and 7,
in names only.

## Context

The smart contract named the wallet an entry belongs to `player`: the entry's
field (ADR-0003 §1), the account of `withdraw` and the argument of `deposit`,
and both money events. The owner: the smart contract has no player. On
the server a player is a person at the bench, with no wallet; an entry belongs to
a wallet, whoever the operator credits, and the platform's fee is an ordinary
entry (ADR-0001 point 11).

`Withdrawn { player, mint, amount, paid }` (ADR-0005 §7) carries this payout as
`amount` and the total paid after it as `paid`; the name `paid` did not say
which of the two it is.

## Decision

1. **The wallet an entry belongs to is the receiver.** Every name in the
   smart contract, its IDL, the SDK and the tests that said `player` says
   `receiver`: the entry's field, `withdraw`'s accounts `receiver` and
   `receiver_token_account`, `deposit`'s argument `receiver`, the field of
   `Deposited` and of `Withdrawn`, and `BalanceEntry.receiver` in the SDK.
2. **`Withdrawn` is `{ receiver, mint, amount, total_paid }`.** `amount` is
   this payout; `total_paid` is what the Vault has paid the receiver in that
   mint after it. The paid record keeps its field `paid`.
3. **No byte changes.** The leaf `sha256(0x00 ‖ receiver ‖ mint ‖ balance ‖
   released)`, the paid record's seeds `["paid", receiver, mint]`, the order of
   every instruction's accounts, the instruction data, and each event's
   layout and discriminator are what they were.

## Consequences

- A client that reads the IDL by field name renames its fields; nothing is
  deployed, so nothing on chain changes.
- The bodies of ADR-0001 to ADR-0006 keep the word "player" where they mean
  the entry's wallet; read it as "receiver".
- The golden vectors (`programs/r8-stochastic/vectors/`) name the field
  `receiver`.

## Rejected

- **`paid` for this payout and `total_paid` for the total.** `paid` would then
  mean the payout in the event and the total in the paid record.
- **The receiver in `withdraw` only**, `deposit` and `Deposited` keeping
  `player`. The owner chose one name throughout the smart contract.
