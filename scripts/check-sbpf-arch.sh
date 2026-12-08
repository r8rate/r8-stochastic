#!/usr/bin/env bash
#
# The built program is SBPF v3.
#
# SIMD-0500 refuses the deployment of SBPF v0, v1 and v2 programs; it is active
# on devnet since epoch 1224 (2026-11-30). cargo-build-sbf builds v0 unless
# given `--arch v3`, and a v0 binary fails its deploy with `Detected
# sbpf_version required by the executable which are not enabled` (ADR-0010).
# The SBPF version is in the ELF header, so this reads it: an ELF64,
# little-endian, `e_machine` 0xf7 (EM_BPF, offset 18, u16) and `e_flags` 3
# (offset 48, u32). A v3 build is EM_BPF; a v0 build is 0x107 (EM_SBF), so a
# 0x107 file is not v3 whatever its flags. `od`, not readelf: a CI runner may
# lack it.
#
# Usage: scripts/check-sbpf-arch.sh <path.so>

set -euo pipefail

if [ $# -ne 1 ]; then
    echo "usage: $0 <path.so>" >&2
    exit 2
fi

so="$1"

if [ ! -f "$so" ]; then
    echo "FAIL: no artifact at ${so}"
    exit 1
fi

# The little-endian unsigned integer of <count> bytes at <offset>, or nothing
# when the file is shorter than that.
le_uint() {
    local offset="$1" count="$2" value=0 bits=0 byte bytes
    bytes="$(od -An -v -t u1 -j "$offset" -N "$count" "$so" 2>/dev/null | tr -s '[:space:]' ' ')"
    # shellcheck disable=SC2086
    set -- $bytes
    [ $# -eq "$count" ] || return 0
    for byte in "$@"; do
        value=$((value + (byte << bits)))
        bits=$((bits + 8))
    done
    echo "$value"
}

magic="$(od -An -v -t x1 -N 6 "$so" 2>/dev/null | tr -d '[:space:]')"
if [ "$magic" != "7f454c460201" ]; then
    echo "FAIL: ${so} is not an ELF64 little-endian file"
    exit 1
fi

machine="$(le_uint 18 2)"
if [ "$machine" != "247" ]; then
    echo "FAIL: ${so} is not an SBPF v3 ELF (e_machine=0x$(printf '%x' "${machine:-0}"), want 0xf7)"
    exit 1
fi

flags="$(le_uint 48 4)"
if [ "$flags" != "3" ]; then
    echo "FAIL: ${so} is SBPF e_flags=${flags:-none}, not v3 (3)"
    exit 1
fi
echo "ok: ${so} is SBPF v3 (e_machine 0xf7, e_flags 3)"
