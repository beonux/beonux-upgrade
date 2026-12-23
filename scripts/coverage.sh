#!/usr/bin/env bash
# Zero-dependency Rust LLVM 100% coverage enforcement gate for beonux-upgrade.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
TMP_COV="$(mktemp -d)"
trap 'rm -rf "$TMP_COV"' EXIT
RUSTUP_SYSROOT="$(rustc --print sysroot)"
LLVM_BIN="$(find "$RUSTUP_SYSROOT/lib/rustlib" -type d -name bin 2>/dev/null | head -n1 || true)"
LLVM_PROFDATA="${LLVM_BIN:+${LLVM_BIN}/llvm-profdata}"
LLVM_COV="${LLVM_BIN:+${LLVM_BIN}/llvm-cov}"
[ -x "${LLVM_PROFDATA:-}" ] || LLVM_PROFDATA="$(command -v llvm-profdata)"
[ -x "${LLVM_COV:-}" ] || LLVM_COV="$(command -v llvm-cov)"

CARGO_TARGET_DIR="${TMP_COV}/target" \
RUSTFLAGS="-C instrument-coverage" \
LLVM_PROFILE_FILE="${TMP_COV}/u-%p-%m.profraw" \
    cargo test --quiet

"$LLVM_PROFDATA" merge -sparse "${TMP_COV}"/u-*.profraw -o "${TMP_COV}/u.profdata"

OBJS=()
while IFS= read -r b; do OBJS+=("--object" "$b"); done < <(
    find "${TMP_COV}/target/debug" -type f -executable \
        \( -name 'beonux_upgrade-*' -o -name 'cli_integration-*' -o -name 'beonux-upgrade' \) \
        ! -name '*.d' ! -name '*.so' | sort -u
)
FIRST="${OBJS[1]}"
REST=("${OBJS[@]:2}")

REPORT="$("$LLVM_COV" report \
    --instr-profile="${TMP_COV}/u.profdata" \
    --ignore-filename-regex='(/rustc/|/\.cargo/|/tests/)' \
    "$FIRST" "${REST[@]}")"
echo "$REPORT"

TOTAL_LINE="$(printf '%s\n' "$REPORT" | awk '/^TOTAL[[:space:]]/ { print $0 }')"
REGION_COV="$(printf '%s\n' "$TOTAL_LINE" | awk '{ gsub("%", "", $4); print $4 }')"
FUNC_COV="$(printf '%s\n' "$TOTAL_LINE" | awk '{ gsub("%", "", $7); print $7 }')"
LINE_COV="$(printf '%s\n' "$TOTAL_LINE" | awk '{ gsub("%", "", $10); print $10 }')"

echo "[coverage] Rust beonux-upgrade: regions=${REGION_COV}% functions=${FUNC_COV}% lines=${LINE_COV}%"
python3 -c "
import sys
region_cov = float('$REGION_COV')
func_cov = float('$FUNC_COV')
line_cov = float('$LINE_COV')
if region_cov < 100.0 or func_cov < 100.0 or line_cov < 100.0:
    print(f'[coverage] FAIL: expected 100.00% Rust region/func/line coverage, got regions={region_cov}% functions={func_cov}% lines={line_cov}%', file=sys.stderr)
    sys.exit(1)
print('[coverage] PASS: Rust beonux-upgrade achieved 100.00% region, function, and line coverage.')
"
