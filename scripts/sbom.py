#!/usr/bin/env python3
"""Deterministic SPDX 2.3 JSON SBOM generator for `beonux/beonux-upgrade`."""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

SPDX_VERSION = "SPDX-2.3"
SCHEMA_VERSION = "beonux.sbom.v1"
REPO_NAME = "beonux-upgrade"
NAMESPACE_BASE = "https://beonux.org/spdx"


def names_from_git(root: Path) -> list[str]:
    """The names that git knows. None without git, or outside a repository."""
    git_bin = shutil.which("git")
    if not git_bin:
        return []
    res = subprocess.run(  # noqa: S603
        [git_bin, "-C", str(root), "ls-files", "-z"],
        capture_output=True,
        check=False,
    )
    said = "" if res.returncode else res.stdout.decode("utf-8")
    return [name for name in said.split("\0") if name]


def list_tracked_files(root: Path) -> list[Path]:
    """Return sorted regular tracked files (falling back to tree scan)."""
    files = [root / name for name in sorted(names_from_git(root))]
    files = files or [path for path in sorted(root.rglob("*")) if ".git" not in path.parts]
    return [path for path in files if path.is_file() and not path.is_symlink()]


def sha256_file(path: Path) -> str:
    """Compute lowercase hexadecimal SHA-256 digest of `path`."""
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def build_spdx_document(root: Path) -> dict[str, object]:
    """Construct a deterministic SPDX 2.3 JSON document for `root`."""
    files = list_tracked_files(root)
    entries: list[dict[str, object]] = []
    agg = hashlib.sha256()
    for idx, fpath in enumerate(files, start=1):
        rel = fpath.relative_to(root).as_posix()
        digest = sha256_file(fpath)
        agg.update(f"{rel}:{digest}\n".encode())
        entries.append(
            {
                "SPDXID": f"SPDXRef-File-{idx}",
                "fileName": rel,
                "checksums": [{"algorithm": "SHA256", "checksumValue": digest}],
            }
        )
    tree_hash = agg.hexdigest()
    return {
        "spdxVersion": SPDX_VERSION,
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"beonux-{REPO_NAME}",
        "documentNamespace": f"{NAMESPACE_BASE}/{REPO_NAME}/{tree_hash[:16]}",
        "creationInfo": {
            "created": "2026-01-01T00:00:00Z",
            "creators": ["Tool: beonux-sbom-0.0.1"],
        },
        "beonuxSchema": SCHEMA_VERSION,
        "repository": f"beonux/{REPO_NAME}",
        "fileCount": len(entries),
        "treeSha256": tree_hash,
        "files": entries,
    }


def serialize_spdx(doc: dict[str, object]) -> str:
    """Serialize an SPDX document deterministically."""
    return json.dumps(doc, indent=2, sort_keys=True) + "\n"


def compared_builds(root: Path) -> tuple[bool, int, str]:
    """Build the SBOM twice and assert byte-for-byte reproducibility."""
    first = serialize_spdx(build_spdx_document(root))
    second_doc = build_spdx_document(root)
    second = serialize_spdx(second_doc)
    return first == second, int(second_doc["fileCount"]), str(second_doc["treeSha256"])


def main(argv: list[str] | None = None) -> int:
    """CLI entry point supporting `--verify` and `--output <path>`."""
    args = argv if argv is not None else sys.argv[1:]
    root = Path(__file__).resolve().parents[1]
    if "--verify" in args:
        ok, count, digest = compared_builds(root)
        if not ok:
            print("[sbom] FAIL: non-deterministic SBOM output", file=sys.stderr)
            return 1
        print(
            f"[sbom] PASS: beonux/{REPO_NAME} SPDX-2.3 deterministic "
            f"(files={count}, tree_sha256={digest[:16]}...)"
        )
        return 0
    payload = serialize_spdx(build_spdx_document(root))
    if "--output" in args:
        out_path = Path(args[args.index("--output") + 1])
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(payload, encoding="utf-8")
        return 0
    sys.stdout.write(payload)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
