#!/usr/bin/env bash
# Zero-dependency Rust LLVM coverage report & gate for beonux-upgrade.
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
CARGO_TARGET_DIR="${TMP_COV}/target" RUSTFLAGS="-C instrument-coverage" LLVM_PROFILE_FILE="${TMP_COV}/u-%p-%m.profraw" cargo test --quiet
"$LLVM_PROFDATA" merge -sparse "${TMP_COV}"/u-*.profraw -o "${TMP_COV}/u.profdata"
OBJS=()
while IFS= read -r b; do OBJS+=("--object" "$b"); done < <(find "${TMP_COV}/target/debug" -type f -executable \( -name 'beonux_upgrade-*' -o -name 'cli_integration-*' -o -name 'beonux-upgrade' \) ! -name '*.d' ! -name '*.so' | sort -u)
FIRST="${OBJS[1]}"; REST=("${OBJS[@]:2}")
"$LLVM_COV" report --instr-profile="${TMP_COV}/u.profdata" --ignore-filename-regex='(/rustc/|/\.cargo/|/tests/)' "$FIRST" "${REST[@]}"
