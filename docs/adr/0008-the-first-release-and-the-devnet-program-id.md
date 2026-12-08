# ADR-0008 — the first release, v0.1.0, and the devnet program id

> **Points 2 and 5 amended by ADR-0010**: the first tag deployed is `v0.1.1`,
> its devnet deploy is the first deploy, and append-only starts from v0.1.1.

Date: 2026-11-27. Status: **accepted** (the owner, in the release task for r8rate/r8-stochastic-app#7).

Amends / Supersedes: none. Replaces the "placeholder" status of the program ids and the "before the first deploy" clause of the append-only rule in `AGENTS.md`.

## Context

The skeleton carried two program ids, called placeholders with throwaway keypairs, and `security_txt!` values that were all `PLACEHOLDER_*`. A first release tag needs both settled. The server needs the devnet id from one place.

## Decision

1. The two ids already in `declare_id!` and `Anchor.toml` are final and the owner's: the default build (mainnet arm) `9QgzNNyDtxtjdB526LPimHFyzHbHA495wwR4h1K2nSN7`, the `--features devnet` build `GLEn8B6uvXEZ7bbY2qARSDafjmqD52SJVUNy3BvPaJjt`. Their keypairs sit in the gitignored `target/deploy/`, backed up by the owner outside the repository, and are never committed. Both addresses were checked unused on devnet and mainnet on 2026-11-27.
2. The devnet deploy of v0.1.0 is the first deploy. From v0.1.0 error codes and account layouts are append-only.
3. The SDK exports the devnet id as `R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS` (`sdk/programAddresses.ts`). The generated `R8_STOCHASTIC_PROGRAM_ADDRESS` stays the default build's (mainnet-arm) id.
4. `security_txt!` per build:
   - default build: name `R8 Stochastic`, project_url `https://r8rate.com`, contacts `email:security@r8rate.com`, policy `https://r8rate.com/security`;
   - `--features devnet` build: name `R8 Stochastic`, project_url `https://r8rate.dev`, contacts `email:security@r8rate.dev`, policy `https://r8rate.dev/security`.
5. The first tag is `v0.1.0`.

## Consequences

- Code and docs changed: the "placeholder" wording of the ids (`Anchor.toml`, `lib.rs`, `README.md`, `AGENTS.md`, `docs/agents/build-and-test.md`, `scripts/devnet-rehearsal.sh`); `AGENTS.md`'s append-only rule; two cfg-gated `security_txt!` blocks and tests in `security.rs`; `docs/SECURITY.md`.
- `scripts/gate.sh`: `check-security-txt.sh` enforces in `program`; the `rust` suite runs the security tests under `--features devnet`.
- SDK: `R8_STOCHASTIC_DEVNET_PROGRAM_ADDRESS`, held to `Anchor.toml` by `sdk/tests/programAddresses.test.ts`.
- `release.yml` publishes the devnet IDL (`target/idl/r8_stochastic-devnet.json`) in the parts artifact and the release artifact.
- The `.github/expected-executable-hash*.txt` pins land in a later commit, measured by the release dry run.

## Rejected

- The server keeps the devnet id in its own config: two sources of truth.
- Fresh keypairs and ids: the owner keeps the existing ones.
- One shared `security_txt` for both builds: the owner chose one per domain.
