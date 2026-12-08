# ADR-0010 — SBPF v3, and the tag v0.1.1

Date: 2026-12-04. Status: **accepted** (owner decision, session of
2026-12-04).

Amends / Supersedes: amends ADR-0008 points 2 and 5; supersedes ADR-0009
point 4.

## Context

Solana feature SIMD-0500, "Disable deployment of SBPF v0, v1 and v2
programs" (`B8JJXCy5amZyWG9r7EnUYLwzXSXTxG7GZ1qZ1qggo83g`), became active on
devnet at epoch 1224 (2026-11-30). It is still inactive on mainnet.

Every build here was SBPF v0, cargo-build-sbf's default. The owner's devnet
deploy of the tag `v0.1.0` failed with `Detected sbpf_version required by the
executable which are not enabled`. Nothing was deployed; one buffer was
stranded, which the owner closes.

`v0.1.0` sits at `61219fd`. ADR-0009 point 4's recut of it never happened.

Two tools cannot build v3 as they stand:

- the release image `solanafoundation/solana-verifiable-build:3.1.14` has no
  sbpfv3 sysroot (`can't find crate for core ... the sbpfv3-solana-solana
  target may not be installed`);
- anchor-cli 1.1.2's `anchor build` pins platform-tools v1.52, which has no
  sbpfv3 sysroot either. It forwards `-- --arch v3` and fails the same way,
  and it refuses a second `--tools-version`.

cargo-build-sbf 4.3.0 with `--arch v3`, under its default platform-tools
v1.57, builds this program. The v3 ELF has `e_machine` 0xf7 (EM_BPF) and
`e_flags` 3; the v0 one has `e_machine` 0x107. A v3 build deploys on a local
validator cloned from the devnet feature set and from the mainnet one.

## Decision

1. **Both builds are SBPF v3.**
   - Development and the gate build with `scripts/build-program.sh
     [--devnet]`: `anchor idl build` for the IDL, then `cargo build-sbf --arch
     v3` for the `.so`. `anchor build` is not the build, because anchor-cli
     1.1.2 pins platform-tools v1.52.
   - The release builds with `solana-verify build --arch v3` in the image
     `solanafoundation/solana-verifiable-build:4.3.0`, digest
     `sha256:12fd4c0a0790f0fc41ef74b0cdb6bccc167ba6137eb1adb749bac649481c86bd`.
   - `scripts/check-sbpf-arch.sh` enforces it: it requires `e_machine` 0xf7
     and `e_flags` 3. It runs in `scripts/gate.sh program`, and in the release
     workflow on both deterministic artifacts on every trigger.
2. **The next tag is `v0.1.1`, cut from `main`.** `v0.1.0` stays at
   `61219fd`, never deployed.
3. **v0.1.1's devnet deploy is the first deploy.** Error codes and account
   layouts are append-only from v0.1.1. This amends ADR-0008 points 2 and 5,
   and supersedes ADR-0009 point 4.

## Consequences

- New executable-hash pins, measured with solana-verify 0.5.1 in image 4.3.0
  at the digest above, `--arch v3`, on commit `e6dfc63`. The program source
  does not change.
  - default build: `ffc17bd5da13b73ce6229d7dd67aacd9229133437e187c9506afd22cb9f8586e`
  - `--features devnet`: `c7ff01b792e88660fecdc074d21e538ce5ce8c8f55462574525a6fb9b6171e05`
- The CU figures in `docs/agents/cu-rules.md` were measured on an SBPF v0
  build; they were measured again on v3 (2026-12-04). Every cell's floor is
  lower by 1 145 to 1 691 CU.
- `scripts/gate.sh`, the rehearsal, the first-deploy wizard (default tag
  `v0.1.1`, an arch check on the release artifact) and
  `docs/agents/build-and-test.md` build or check v3.

## Rejected

- **Recutting `v0.1.0` again.** A tag that moved twice misleads anyone who
  fetched it.
- **Staying on SBPF v0.** Devnet refuses it now, and mainnet will once
  SIMD-0500 activates there.
- **Upgrading anchor** to get a v3 `anchor build`. That is outside this
  release, and it would move the IDL and the generated code.
