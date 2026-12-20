#!/usr/bin/env bash
# Performance benchmark harness covering 100% of beonux-upgrade features.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
cargo bench --bench upgrade_bench
