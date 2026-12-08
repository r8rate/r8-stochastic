# Building and testing

> **MUST be read before:** running any build or any suite; adding a crate,
> a feature or a test harness; reading a red suite and concluding anything.

Owned by this file. `AGENTS.md` carries only the pointer and the one rule that
gets violated blind: `--manifest-path`, never `-p tests-svm`.

Several measurements below were taken in r8-contracts, the repo this layout
comes from, and are marked so. They are the reason a rule exists; they were not
re-measured here.

```bash
npm install            # TS toolchain (codama, kit, litesvm, vitest, tsc)
scripts/build-program.sh # the program, SBPF v3 — mainnet-arm id; devnet: scripts/build-program.sh --devnet
npm test               # sdk/tests: the client, no built .so needed
npm run typecheck      # tsc over scripts/, sdk/ and tests/ — its own gate
npm run test:program   # tests/: the generated client against the .so in LiteSVM (Node >= 23)
npm run sdk:check && npm run sdk:client:check   # generated files are current
cargo test --workspace # the program's native unit tests
cargo test -p r8-stochastic --features devnet --lib program_id_tests   # the devnet arm of declare_id!
cargo nextest run --manifest-path tests-svm/Cargo.toml --no-fail-fast   # instruction layer
cargo deny check advisories licenses                               # the tree that ships
cargo deny --manifest-path tests-svm/Cargo.toml check advisories   # the harness's own lock
cargo clippy --workspace --all-targets -- -D warnings   # the program's lint table binds only here
cargo clippy --manifest-path tests-svm/Cargo.toml --all-targets -- -D warnings
```

`scripts/gate.sh [--detach] [suite …]` runs that list with the prerequisites
wired in. The suites are `docs fmt ts rust svm program deny clippy`; with no
argument it runs all eight in that order. Each suite's full output goes to
`target/gate/<suite>.log` and stdout carries one `PASS`/`FAIL` line per suite.
`ts`, `rust`, `svm` and `program` state a test total; green commands with no
total found is a FAIL, because a count that drops is how coverage leaves.

`cargo nextest` is required (`cargo install cargo-nextest --locked`): it gives
every test its own process. `tests-svm` builds at opt-level 3 (its own
`[profile.test]`).

## The build is SBPF v3, and `anchor build` is not the build

SIMD-0500 refuses the deployment of SBPF v0, v1 and v2 programs; it is active
on devnet since epoch 1224 (2026-11-30), and mainnet follows when it activates
there. A plain `anchor build` produces SBPF v0, which devnet refuses to deploy
(ADR-0010). Nor can `anchor build -- --arch v3` replace it: anchor-cli 1.1.2
pins platform-tools v1.52, which has no sbpfv3 sysroot (`can't find crate for
core ... the sbpfv3-solana-solana target may not be installed`). So
`scripts/build-program.sh [--devnet]` is the build: `anchor idl build` for the
IDL (byte-identical to `anchor build`'s, measured for both arms on 2026-12-04)
and `cargo build-sbf --arch v3` for the `.so`, under cargo-build-sbf 4.3.0's
default platform-tools v1.57 (rustc 1.95.0). The release builds v3 with
`solana-verify build --arch v3` in image 4.3.0. `scripts/gate.sh program` and
the release workflow run `scripts/check-sbpf-arch.sh` on the artifact, which
reds anything but `e_machine` 0xf7 with `e_flags` 3.

## `tests-svm` is excluded from the workspace

**It keeps its own lockfile, and that is a safety property rather than
tidiness.** Measured in r8-contracts: a test crate added as a workspace
*member* moved the deployed `.so`. `litesvm 0.15.2` requires
`solana-short-vec ~3.2.2`, that crate sits inside the program's own tree, and
cargo's one-version-per-range unification downgraded it workspace-wide. Any
member can do this. Hence `--manifest-path tests-svm/Cargo.toml`, never
`-p tests-svm`; `.claude/hooks/bash-guard.sh` denies the `-p` form.

`tests-svm/Cargo.toml` also carries an empty `[workspace]` table. It stops
cargo's ancestor walk, so the crate resolves inside a worktree nested under the
main checkout (`docs/agents/port-lessons.md` §3).

## One `target/`, two builds

`scripts/build-program.sh` and `scripts/build-program.sh --devnet` write the
same two files, `target/deploy/r8_stochastic.so` and `target/idl/r8_stochastic.json`. Whichever ran
last is what every suite reads. Both harnesses compare the IDL's `address`
with the id they were compiled for and stop at the first test with
`the .so in target/deploy is stale` (measured here: a devnet build left in
`target/` reds `svm` and `program` with that sentence). `scripts/gate.sh`
rebuilds the default before each suite that reads an artifact.

`target/deploy/` also holds the two program keypairs (the owner's ids,
ADR-0008; the owner backs them up outside the repo). `cargo clean` and `rm -rf target` delete them. Measured here:
the next `anchor build` then writes a NEW `target/deploy/r8_stochastic-keypair.json`
for an unrelated address, and leaves `declare_id!`, `Anchor.toml` and the IDL's
`address` as they were. So a keypair in `target/deploy/` is the declared id's
only if `solana-keygen pubkey` on it says so. Nothing in the gate needs the
keypairs — the declared ids are in the source — but a deploy at those ids
does, so move them aside before wiping `target/` if they still matter.

## The npm LiteSVM binding and the Node ABI

**Run the TS program suite on Node ≥ 23** (`process.versions.modules ≥ 131`).
`scripts/gate.sh program` refuses to run below that floor.

The reason, measured in r8-contracts (root-caused 2026-08-05, upstream
`LiteSVM/litesvm#171`): the prebuilt `litesvm-linux-x64-gnu` addon aborts the
whole Node process with a bare `std::bad_alloc` under some ABIs. It aborts
after the test body has passed, so it reads as a worker that exited, not as a
failed assertion. On the same file with the two runtimes interleaved: Node
22.14.0 (ABI 127) — 5 aborts in 20; Node 24.19.0 (ABI 137) — 0 in 20. What
tripped it under ABI 127 was not the number of SBF invocations but transactions
that FAIL and transactions that create accounts — the shapes that roll an
account snapshot back.

`npm run test:program` runs one `vitest` process, files in parallel, one fork
per file: the fork isolates the native addon, and parallel forks are safe at
this ABI floor. Volume work — replays, batteries, hostile matrices — belongs in
`tests-svm/`; a file under `tests/` stays SDK-facing acceptance with a handful
of transactions.

**Two process lessons from that hunt.** The abort rate had huge run-to-run
variance (the same commit gave 30 and 56 aborts on consecutive suite runs), so
a claim about a flaky rate is a paired, interleaved A/B or it is noise. And one
confirming measurement is not confirmation: a wrong trigger passed a paired
test and then died on the next one. The cheap check that would have caught it
first — *what runtime is this?* — went unasked for an hour.

## `npm run typecheck` is its own gate

**`tsc` runs in no other command, so nothing else checks the TypeScript type
layer.** vitest and tsx strip types without checking them. In r8-contracts a
one-line typing break survived nine commits, four suites and both regeneration
gates; `tsc --noEmit` was red the whole time and nobody ran it.

It is deliberately not folded into `npm test`: a red type layer must not read
as a red test.

Its type input is declared: `@types/node` is a direct devDependency. A gate
whose type input arrives by a hoist from another package goes red the day that
package moves.

## The run list is the only coverage that exists

A task's "run" list is the only coverage there is. In r8-contracts, through a
whole feature every dispatch ran the Rust suites and none ran the TS program
suite; by the time one did, that layer had accumulated stale snapshots, a
helper that no longer built a valid account, and assertions against a removed
field. Eight green reports in a row said nothing about the layer nobody asked
for. **A layer absent from the run list is a layer nobody is checking.** When a
change can reach a layer, name its suite.

## A cached SBF build says nothing

A cached `cargo-build-sbf` prints `Finished` in a fraction of a second and
emits no diagnostics at all. A claim about the SBF build — a warning, a stack
frame, a size — comes from a run where the crate actually compiled
(`docs/agents/port-lessons.md` §2).

## The gate on this documentation itself

`scripts/check-agent-docs.sh`: every path `AGENTS.md`, the indexes and the
files here name resolves; every file here states which actions require it;
every ADR has an index row; every file in `docs/` opens with a banner. Run it
after editing `AGENTS.md` or anything in `docs/`. `scripts/gate.sh docs` runs
it with `scripts/check-no-keypairs.sh`, the hook's test table and
`scripts/test-release-tag.sh`.
