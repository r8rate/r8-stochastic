#!/usr/bin/env bash
#
# The `security_txt!` release gate.
#
# Two separate assertions over the BUILT artifact, not over the source — the
# source is not what gets deployed, and `lto = "fat"` is exactly the kind of
# thing that could drop a `#[no_mangle]` static without anyone noticing:
#
#   1. PRESENCE — the `.security.txt` block survived the build and carries the
#      four fields the specification requires. Enforced ALWAYS, on every
#      trigger. A binary with no contact block is not shippable at any stage.
#   2. PLACEHOLDERS — no `PLACEHOLDER_*` value survives. The owner's values
#      are in (ADR-0008), so a surviving placeholder is a regression.
#      `--report-only` downgrades this one to a printed list.
#
# The release workflow enforces (1) on every run and (2) on tag builds only
# (its dry run passes `--report-only`); `scripts/gate.sh program` enforces
# both.
#
# Usage: scripts/check-security-txt.sh [--report-only] [PATH_TO_SO]

set -euo pipefail

REPORT_ONLY=0
SO_PATH=""

while [ $# -gt 0 ]; do
    case "$1" in
    --report-only) REPORT_ONLY=1 ;;
    -h | --help)
        sed -n '2,22p' "$0"
        exit 0
        ;;
    -*)
        echo "unknown flag: $1" >&2
        exit 2
        ;;
    *) SO_PATH="$1" ;;
    esac
    shift
done

SO_PATH="${SO_PATH:-target/deploy/r8_stochastic.so}"

if [ ! -f "$SO_PATH" ]; then
    echo "FAIL: no artifact at ${SO_PATH} — run \`scripts/build-program.sh\` first" >&2
    exit 1
fi

echo "security_txt gate over ${SO_PATH} ($(wc -c <"$SO_PATH") bytes)"

# ── 1. presence ────────────────────────────────────────────────────────────
#
# `grep -a` treats the binary as text; the sentinels are the crate's own
# constants (`SECURITY_TXT_BEGIN` / `SECURITY_TXT_END`), seven `=` each side.
# Note the block sits in `.rodata`, not in a section named `.security.txt`:
# solana-security-txt 1.1.3 gates its `link_section` on `target_arch = "bpf"`
# and platform-tools builds `sbf-solana-solana`. Scanning the whole file is
# therefore the only correct presence test, and it is also what the upstream
# `query-security-txt` reader does.
missing=0
for sentinel in "=======BEGIN SECURITY.TXT V1=======" "=======END SECURITY.TXT V1======="; do
    if ! grep -aqF "$sentinel" "$SO_PATH"; then
        echo "FAIL: \`${sentinel}\` absent from the binary" >&2
        missing=1
    fi
done
for field in name project_url contacts policy; do
    if ! grep -aqF "$field" "$SO_PATH"; then
        echo "FAIL: required security.txt field \`${field}\` absent from the binary" >&2
        missing=1
    fi
done
if [ "$missing" -ne 0 ]; then
    echo "FAIL: the security.txt block did not survive into the artifact." >&2
    echo "      Check that \`security_txt!\` is not gated out (feature no-entrypoint)" >&2
    echo "      and that LTO has not dropped the #[no_mangle] static." >&2
    exit 1
fi
echo "  ok: security.txt block present with all four required fields"

# ── 2. placeholders ────────────────────────────────────────────────────────
#
# The marker is `PLACEHOLDER_`, defined once in
# programs/r8-stochastic/src/security.rs, where a unit test asserts that no
# field carries it — this grep is the same check over the built artifact.
found=$(grep -ao 'PLACEHOLDER_[A-Z0-9_]*' "$SO_PATH" | sort -u || true)

if [ -z "$found" ]; then
    echo "  ok: no PLACEHOLDER_* value in the artifact"
    exit 0
fi

count=$(printf '%s\n' "$found" | wc -l)
echo "  ${count} unfilled security_txt placeholder(s) in the artifact:"
printf '    %s\n' $found

if [ "$REPORT_ONLY" -eq 1 ]; then
    echo "  (report-only: not a release build, so this is not fatal)"
    exit 0
fi

cat >&2 <<'EOF'
FAIL: unfilled security_txt placeholders in a RELEASE artifact.
      The name, project URL, contacts and policy are owner values, and they
      block the first mainnet deploy. Fill them in
      programs/r8-stochastic/src/security.rs, rebuild, and re-tag.
EOF
exit 1
