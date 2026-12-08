#!/usr/bin/env bash
#
# The build of the program: SBPF v3, and its IDL.
#
# Writes the two files every suite and the rehearsal read,
# `target/deploy/r8_stochastic.so` and `target/idl/r8_stochastic.json`.
# `anchor build` is not the build: anchor-cli 1.1.2 pins platform-tools v1.52,
# which has no sbpfv3 sysroot, and devnet refuses to deploy the SBPF v0 it
# builds by default (ADR-0010). So the IDL comes from `anchor idl build` and
# the `.so` from `cargo build-sbf --arch v3`, under cargo-build-sbf's default
# platform-tools (v1.57 for 4.3.0).
#
# Usage: scripts/build-program.sh [--devnet]
#
#   --devnet   `--features devnet`: the devnet id and security.txt

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

idl_args=()
sbf_args=()
case "${1:-}" in
"") ;;
--devnet)
    idl_args=(-- --features devnet)
    sbf_args=(--features devnet)
    ;;
*)
    echo "usage: $0 [--devnet]" >&2
    exit 2
    ;;
esac

step() {
    echo "+ $*"
    "$@"
}

mkdir -p target/idl
step anchor idl build -o "$REPO_ROOT/target/idl/r8_stochastic.json" ${idl_args[@]+"${idl_args[@]}"}
step cargo build-sbf --arch v3 --manifest-path programs/r8-stochastic/Cargo.toml ${sbf_args[@]+"${sbf_args[@]}"}
