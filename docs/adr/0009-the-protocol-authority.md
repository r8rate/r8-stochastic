# ADR-0009 — the administrator is the protocol authority

> **Point 4 superseded by ADR-0010**: `v0.1.0` was never recut; it stays at
> `61219fd`, never deployed, and the next tag is `v0.1.1`.

Date: 2026-12-01. Status: **accepted** (owner decision, session of
2026-12-01).

Amends / Supersedes: amends ADR-0001 points 8 to 10 and ADR-0002 points 3
and 6, in names only. Recuts the tag `v0.1.0` of ADR-0008 point 5.

## Context

The role that lists mints, names the operator, pauses the smart contract and
replaces itself was called the administrator. In `r8-stochastic-app` the
staff roles are Moderator and Manager, and the owner confused Administrator
with them. r8-contracts calls the same role the protocol authority.

The tag `v0.1.0` was cut at `61219fd` before this rename. Nothing is deployed
(the devnet id held no account on 2026-12-01) and the server has not synced
the tag, so ADR-0008's append-only rule has not started.

## Decision

1. **The role is the protocol authority.** Every name in the smart contract,
   its IDL, the SDK, the tests, the scripts and the docs that said
   `administrator` says `protocol_authority` (`protocolAuthority` in
   TypeScript): `Config.protocol_authority`, the signer account of every
   instruction the role signs, the argument of `initialize_config`, the
   instruction `set_protocol_authority`, the event `ProtocolAuthoritySet
   { previous, protocol_authority }`, the field of `ConfigInitialized`, and the
   error `NotProtocolAuthority`. In Russian: «мультисиг протокола».
2. **Bytes that change**: the discriminator of `set_protocol_authority` and of
   the event `ProtocolAuthoritySet` (both hash the name), and hence the `.so`
   and both executable-hash pins.
3. **Bytes that stay**: the `Config` layout and its discriminator, the error
   code of `NotProtocolAuthority` (the variant keeps its place), every
   instruction's account order and data, and every other discriminator.
4. **`v0.1.0` is recut** on the commit that carries this rename. The old tag
   at `61219fd` is deleted, locally and on origin. ADR-0008 holds as written:
   v0.1.0's devnet deploy is the first deploy.

## Consequences

- The bodies of ADR-0001 to ADR-0008 keep the word "administrator"; read it as
  "protocol authority".
- A bare "authority" still means none of these: the upgrade authority, the
  `event_authority` account of `emit_cpi!`, or a mint's authorities.
- The executable-hash pins are measured again for the rename commit.

## Rejected

- **Multisig.** It names the mechanism, not the role, and breaks with
  r8-contracts.
- **Owner.** It is already the Solana account owner, a token account's owner
  and the human owner in these docs.
- **Authority, bare.** It would sit beside `NotUpgradeAuthority` and
  `event_authority`.
- **A new tag v0.2.0 or v0.1.1.** Nothing is deployed or synced against
  v0.1.0; a never-deployed v0.1.0 would only mislead.
