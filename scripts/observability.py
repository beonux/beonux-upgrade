#!/usr/bin/env python3
"""Structured JSON observability and security posture probe for `beonux/beonux-upgrade`."""

from __future__ import annotations

import glob
import json
import re
import sys
from pathlib import Path

SCHEMA_VERSION = "beonux.telemetry.v1"
REPO_NAME = "beonux-upgrade"
SHA_ACTION_RE = re.compile(
    r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_./-]+)?@[0-9a-f]{40}$"
)
USES_RE = re.compile(r"uses:\s+([^\s#]+)")


def count_lean_theorems(root: Path) -> tuple[int, bool]:
    """Return `(theorem_count, sorry_free)` across `proofs/**/*.lean`."""
    lean_files = sorted(glob.glob(str(root / "proofs/**/*.lean"), recursive=True))
    total = 0
    clean = bool(lean_files)
    for lf in lean_files:
        src = Path(lf).read_text(encoding="utf-8")
        if re.search(r"\b(sorry|admit|axiom)\b", src):
            clean = False
        total += len(re.findall(r"^\s*theorem\s+\w+", src, re.MULTILINE))
    return total, clean


def count_fuzz_targets(root: Path) -> int:
    """Count ClusterFuzzLite fuzz target source files under `fuzz/`."""
    rs = glob.glob(str(root / "fuzz/fuzz_targets/fuzz_*.rs"))
    py = glob.glob(str(root / "fuzz/fuzz_*.py"))
    return len(rs) + len(py)


def workflow_count_and_pinning(root: Path) -> tuple[int, bool]:
    """Return `(workflow_count, all_actions_sha_pinned)` for `.github/workflows/*.yml`."""
    wfs = sorted(glob.glob(str(root / ".github/workflows/*.yml")))
    if not wfs:
        return 0, False
    for wf in wfs:
        body = Path(wf).read_text(encoding="utf-8")
        if "permissions:" not in body:
            return len(wfs), False
        for match in USES_RE.finditer(body):
            if not SHA_ACTION_RE.match(match.group(1)):
                return len(wfs), False
    return len(wfs), True


def has_security_proofs(root: Path) -> bool:
    """Return True if a Lean 4 `Security.lean` module exists under `proofs/`."""
    return bool(glob.glob(str(root / "proofs/**/Security.lean"), recursive=True))


def collect_telemetry(root: Path) -> dict[str, object]:
    """Collect a deterministic, machine-readable telemetry snapshot for `root`."""
    theorems, lean_clean = count_lean_theorems(root)
    fuzzers = count_fuzz_targets(root)
    wf_count, wf_pinned = workflow_count_and_pinning(root)
    return {
        "schema": SCHEMA_VERSION,
        "organization": "beonux",
        "repository": REPO_NAME,
        "lean_theorems": theorems,
        "lean_sorry_free": lean_clean,
        "security_proofs": has_security_proofs(root),
        "fuzz_targets": fuzzers,
        "workflows": wf_count,
        "workflows_sha_pinned": wf_pinned,
        "reuse_present": (root / "REUSE.toml").is_file(),
        "licenses_dir": (root / "LICENSES").is_dir(),
        "sbom_generator": (root / "scripts/sbom.py").is_file(),
        "architecture_doc": (root / "docs/ARCHITECTURE.md").is_file(),
        "threat_model_doc": (root / "docs/THREAT_MODEL.md").is_file(),
        "runbook_doc": (root / "docs/RUNBOOK.md").is_file(),
        "scorecard_workflow": (root / ".github/workflows/scorecard.yml").is_file(),
        "codeql_workflow": (root / ".github/workflows/codeql.yml").is_file(),
        "lean_workflow": (root / ".github/workflows/lean.yml").is_file(),
    }


def parse_telemetry_json(raw: str) -> dict[str, object]:
    """Parse and validate a `beonux.telemetry.v1` JSON payload."""
    data = json.loads(raw)
    if not isinstance(data, dict) or data.get("schema") != SCHEMA_VERSION:
        raise ValueError("invalid telemetry schema")
    return data


def main(argv: list[str] | None = None) -> int:
    """CLI entry point printing deterministic JSON observability telemetry."""
    args = argv if argv is not None else sys.argv[1:]
    root = Path(__file__).resolve().parents[1]
    payload = collect_telemetry(root)
    indent = None if "--compact" in args else 2
    print(json.dumps(payload, indent=indent, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
