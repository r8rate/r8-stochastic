# The compute-unit rules

> **MUST be read before:** measuring an instruction's compute units, recording
> a CU figure anywhere, adding a CU test, or reading a CU delta.

Owned by this file: the rules a CU measurement has to follow, and the
figures recorded under them (§Recorded figures). Figures are recorded for
`withdraw`; no instruction has a CU budget or a CU regression test yet, and a
budget needs the owner's margin.

Every rule below comes from r8-contracts, whose measurements established it;
none was re-measured here.

**Every recorded row is a WORST case.** `Account<T>` deserialises the whole
account on every load, so an instruction's CU carries every variable-length
field of every account it loads, whether the handler reads it or not. Measured
in r8-contracts: the same trade at the same state cost 170 227 CU with a
17-byte string in the account and 170 349 with a 256-byte one. Measure at the
maximum of every variable-length field, or the table samples instead of
bounding.

**The regression band is one-sided: it catches a RISE only.** A change that
makes an instruction cheaper must not fail — it must be re-recorded. So a fall
has to be written down by hand or the table overstates the binary. Making the
band two-sided is not the repair: it would fail every legitimate optimisation.

**Every measurement is paired against untouched controls.** Re-record only from
a paired A/B inside one environment. The rows that cannot move under the change
in hand are what prove the harness held still and not just the code. An
unpaired throw written down as a record tightens the one-sided band around
noise.

**A stochastic instruction is recorded from a tail bound, not from a throw.**
`find_program_address` costs about 1 500 CU per bump iteration, so an
instruction that derives a PDA from a varying seed pays a whole number of
those, different per address. In r8-contracts one instruction's spread across
24 fresh addresses was about 21 000 CU. A single measurement of such an
instruction samples the bump lottery, not the instruction; its row comes from
many samples and a fitted tail.

**A deterministic path needs one sample to be a record**: no CPI into a
program whose cost varies and no varying bump search, so a measured delta on it
is a real delta rather than a draw.

**The row-to-row delta is not the cost when the previous record was itself
offset from the measurement.** Subtracting a published record from a fresh
measurement taken in another environment attributes CU to a change that did
not cause it.

**A row is a MEASURED LOWER BOUND on the worst case, not a proven maximum.** A
point outside the searched inputs could cost more. The gate's margin is what
covers that; tightening a gate onto the measurement converts an unproven bound
into a gate that fires on the first point the search missed.

**Every table names its runtime.** The runtimes r8-contracts measured did not
agree, and two recordings of the same runtime are not comparable in absolute
level either.

**A log of re-records is append-only.** A superseded sentence is never edited
or deleted; a marked forward pointer to the entry that supersedes it is what
may be added beside it.

## Recorded figures

### `withdraw` (issue #7)

Measured by `tests-svm/tests/withdraw_limits.rs` (`--no-capture`) on
2026-12-04, on both paths, the live root and the stale root (ADR-0006).
**Build:** SBPF v3 (ADR-0010), `scripts/build-program.sh` of `e6dfc63`
(cargo-build-sbf 4.3.0, `--arch v3`). These figures replace the ones measured
on an SBPF v0 build at `a7690b9` (in git history). Paired in one environment:
two runs of the v0 build of the same source reproduced every recorded v0
floor exactly, and three runs of the v3 build agreed to the CU but for one
upper end (below). v3 is cheaper on every cell, by 1 145 to 1 691 CU at the
floor; first withdrawal / repeat, classic by 1 507 / 1 145 CU at depth 0 and
1 614 / 1 252 at depth 17, Token-2022 by 1 524 / 1 162 and 1 631 / 1 269.
**Runtime:** the Rust `litesvm` 0.16.0 (agave 4.2 crates, its
default mainnet feature set), with the programs it bundles: classic SPL Token
as p-token (`pinocchio_token_program.so`, loaded because
`replace_spl_token_with_p_token` is active), Token-2022 11.0.0, the associated
token account program 1.1.1. A figure is `withdraw`'s top-level `consumed`
line, its CPIs included.

**`withdraw` has no CU budget and no CU regression test yet.** Setting one
needs an owner decision on the margin; these figures are recorded only. They
are the no-miss floor of the bump lottery (below), not worst cases.

**The proof-length limit.** The gated transaction is the one a sender sends
alone: the sender is the fee payer and the only signer, and
`set_compute_unit_limit` and `set_compute_unit_price` precede `withdraw`. A
depth `d` proof is the path of a tree of at most `2^d` entries.

| Message | Size at depth 0 | Bytes per level | Maximum depth | Entries, at most |
| --- | --- | --- | --- | --- |
| legacy, no lookup table | 646 | 32 | 18 (1 223 bytes) | 2^18 = 262 144 |
| v0, the mint's shared lookup table | 434 | 32 | 24 (1 203 bytes) | 2^24 = 16 777 216 |
| v0, a lookup table for the receiver | 341 | 32 | 27 (1 206 bytes) | 2^27 = 134 217 728 |

The instruction data's length prefix grows by one byte from depth 3. The
shared table holds the config, the listing, the mint, the Vault, the token,
associated token account and system programs and the event authority. The
receiver's table holds those and the receiver, the receiver's associated token
account and the paid record: every account a lookup can carry, all but the
signer and the two invoked programs. The gate
`the_maximum_depth_fits_and_one_more_does_not` fails if any of the three
maxima no longer fits the 1 232-byte packet, or if one more level would.

**Compute units: the NO-MISS FLOOR, not a worst case.** Each row is for a
receiver whose two derivations miss no bump, the bottom of the bump lottery
(below). Each cell is the range over 64 such receivers; the typical depth is
17, the smallest `d` with
`2^d ≥ 100 000` entries.

| Mint | Depth | First withdrawal | Repeat | Stale first | Stale repeat |
| --- | --- | --- | --- | --- | --- |
| classic | 0 | 41 448 – 41 488 | 22 119 – 22 159 | 41 452 – 41 515 | 22 123 – 22 186 |
| classic | 17 | 44 908 – 44 929 | 25 579 – 25 600 | 44 912 – 44 933 | 25 583 – 25 604 |
| classic | 18 | 45 109 – 45 130 | 25 780 – 25 801 | 45 113 – 45 134 | 25 784 – 25 805 |
| classic | 24 | 46 315 – 46 336 | 26 986 – 27 007 | 46 319 – 46 340 | 26 990 – 27 011 |
| classic | 27 | 46 918 – 46 939 | 27 589 – 27 610 | 46 922 – 46 950 | 27 593 – 27 614 |
| Token-2022, transfer fee | 0 | 48 301 – 48 322 | 25 122 – 25 143 | 48 305 – 48 314 | 25 126 – 25 126 |
| Token-2022, transfer fee | 17 | 51 761 – 51 782 | 28 582 – 28 603 | 51 765 – 51 786 | 28 586 – 28 607 |
| Token-2022, transfer fee | 18 | 51 962 – 51 983 | 28 783 – 28 804 | 51 966 – 51 987 | 28 787 – 28 808 |
| Token-2022, transfer fee | 24 | 53 168 – 53 189 | 29 989 – 30 010 | 53 172 – 53 191 | 29 993 – 30 012 |
| Token-2022, transfer fee | 27 | 53 771 – 53 792 | 30 592 – 30 613 | 53 775 – 53 796 | 30 596 – 30 617 |

"Stale" columns: the same sends against a root one second past its week
(ADR-0006), measured by the same test, on a separate bench per root, each
receiver sent on both. At the floor a stale send costs 4 CU more than the live
one (every pair's cell floors differ by exactly 4); the paired difference
per sample runs from -36 to +67 CU, the spread below, not a signal. Each stale
first send is a first withdrawal and each stale repeat a repeat: the same
accounts, the same derivations.

A first withdrawal creates the receiver's associated token account and the paid
record; a repeat finds both. A proof level costs about 201 CU (depth 17 to 27). The spread
within a cell (up to 40 CU over the bump test's samples) is spent in the
smart contract's own code, before its first CPI, and varies with the keys of
the send — the receiver's and the sender's, which is a fresh random key on
every send, so an upper end can move by a few CU between runs (46 950 once
against 46 943 for classic at depth 27, stale first send). Its source is
not identified.

**The bump lottery.** Two derivations vary with the receiver: the associated
token account (`[receiver, token program, mint]` under the ATA program) and
the paid record (`["paid", receiver, mint]`). Each failed bump candidate costs
1 500 CU. The ATA is derived three times on a first withdrawal and once on a
repeat; the paid record once on both. So a row's worst case is, live or stale,

- first withdrawal: the cell's upper end + 1 500 × (3 × ATA misses + paid misses)
- repeat: the cell's upper end + 1 500 × (ATA misses + paid misses)

`the_bump_search_is_the_receiver_dependent_cost` holds this over 64 sampled
receivers per mint at depth 0: the per-miss cost is a least-squares fit of
first-minus-repeat against the ATA misses, and the residue left on every
sample after its misses is under one miss. The largest sample: a classic
first withdrawal at 15 weighted misses, 63 948 CU; a Token-2022 one at 29,
91 801 CU.

The tail is a model, not a record or a fit: if each candidate fails
independently with
probability ½, a derivation misses `k` or more times with probability `2^-k`.
The weighted misses then exceed, with probability at most:

| Probability | First withdrawal | Repeat |
| --- | --- | --- |
| 10^-3 | 30 (45 000 CU) | 12 (18 000 CU) |
| 10^-6 | 60 (90 000 CU) | 23 (34 500 CU) |
| 10^-9 | 90 (135 000 CU) | 34 (51 000 CU) |

**The worst case of a row is its floor + 1 500 × the weighted misses**, and no
tail probability has been chosen by the owner, so no worst-case figure is
recorded. The table above is a model, not a record.
