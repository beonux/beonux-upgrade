#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Write the list of parts of a release: an SPDX 2.3 document in JSON.

It names our own crates and every crate from outside that is in them or that
builds them on 64-bit Linux, with version, licence, source and checksum, as
`cargo metadata` and Cargo.lock say. Crates that only the tests use are left
out. Parts of the system, such as GTK, are not crates: the package names them.

The same commit gives the same bytes: the time in it is that of the commit.

    scripts/sbom.py > parts.spdx.json
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tomllib
from datetime import UTC, datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OURS = "Person: Sebastien Rousseau"
# Our own programs that build or check a release and are not in it.
TOOLS = {"xtask"}


def said_by(*call: str) -> str:
    """What a program prints."""
    return subprocess.run(call, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def time_of_commit() -> str:
    """The time of the commit, or the one that SOURCE_DATE_EPOCH names."""
    seconds = os.environ.get("SOURCE_DATE_EPOCH") or said_by("git", "log", "-1", "--format=%ct")
    return datetime.fromtimestamp(int(seconds), UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def needed_by(metadata: dict) -> tuple[list[str], list[tuple[str, str, str]]]:
    """The crates that our own ones lead to, and who needs whom for what."""
    nodes = {node["id"]: node["deps"] for node in metadata["resolve"]["nodes"]}
    waiting, seen, needs = sorted(metadata["workspace_members"]), set(), []
    while waiting:
        crate = waiting.pop()
        if crate in seen:
            continue
        seen.add(crate)
        for other in nodes[crate]:
            for kind in sorted({entry["kind"] or "normal" for entry in other["dep_kinds"]} - {"dev"}):
                needs.append((crate, other["pkg"], kind))
                waiting.append(other["pkg"])
    return sorted(seen), sorted(set(needs))


def is_ours(crate: dict) -> bool:
    """Whether it is of this repository, or of another one of the family."""
    return crate["source"] is None or "//github.com/beonux/" in crate["source"]


def source_of(crate: dict, repository: str) -> str:
    """Where the source of a crate comes from."""
    source = crate["source"]
    if source is None:
        return f"git+{repository}"
    if source.startswith("git+"):
        return re.sub(r"\?[^#]*", "", source).replace("#", "@")
    return f"https://crates.io/api/v1/crates/{crate['name']}/{crate['version']}/download"


def describe(crate: dict, name: str, repository: str, sums: dict[tuple[str, str], str]) -> dict:
    """The entry of one crate."""
    licence = (crate["license"] or "NOASSERTION").replace("/", " OR ")
    entry = {
        "SPDXID": name,
        "name": crate["name"],
        "versionInfo": crate["version"],
        "supplier": OURS if is_ours(crate) else "NOASSERTION",
        "downloadLocation": source_of(crate, repository),
        "filesAnalyzed": False,
        "licenseConcluded": licence,
        "licenseDeclared": licence,
        "copyrightText": "NOASSERTION",
        "externalRefs": [
            {
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": f"pkg:cargo/{crate['name']}@{crate['version']}",
            }
        ],
    }
    total = sums.get((crate["name"], crate["version"]))
    if total:
        entry["checksums"] = [{"algorithm": "SHA256", "checksumValue": total}]
    return entry


def relation(first: str, kind: str, second: str) -> dict:
    """What one part is to another."""
    return {"spdxElementId": first, "relationshipType": kind, "relatedSpdxElement": second}


def crates_of_ours() -> dict:
    """What Cargo says of this workspace, without the tools that are only for its own work."""
    call = ("cargo", "metadata", "--locked", "--format-version=1", "--filter-platform=x86_64-unknown-linux-gnu")
    metadata = json.loads(said_by(*call))
    tools = {crate["id"] for crate in metadata["packages"] if crate["source"] is None and crate["name"] in TOOLS}
    metadata["workspace_members"] = sorted(set(metadata["workspace_members"]) - tools)
    return metadata


def checksums() -> dict[tuple[str, str], str]:
    """The checksum of each crate from outside, by its name and version."""
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    return {(part["name"], part["version"]): part["checksum"] for part in lock["package"] if "checksum" in part}


def main() -> int:
    """Write the list of parts to the standard output."""
    metadata, sums = crates_of_ours(), checksums()
    crates = {crate["id"]: crate for crate in metadata["packages"]}
    seen, needs = needed_by(metadata)
    first = min((crates[key] for key in metadata["workspace_members"]), key=lambda crate: len(crate["manifest_path"]))
    names = {key: re.sub(r"[^\w.-]", "-", f"SPDXRef-{crates[key]['name']}-{crates[key]['version']}") for key in seen}
    title = f"{first['name']}-{first['version']}"
    kinds = {"normal": "DEPENDENCY_OF", "build": "BUILD_DEPENDENCY_OF"}
    commit = said_by("git", "rev-parse", "HEAD").strip()
    document = {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": title,
        "documentNamespace": f"{first['repository']}/parts/{first['version']}/{commit}",
        "creationInfo": {"created": time_of_commit(), "creators": [f"Tool: beonux-sbom-{first['version']}"]},
        "packages": [describe(crates[key], names[key], first["repository"], sums) for key in seen],
        "relationships": [
            *(relation("SPDXRef-DOCUMENT", "DESCRIBES", names[key]) for key in sorted(metadata["workspace_members"])),
            *(relation(names[other], kinds[kind], names[crate]) for crate, other, kind in needs),
        ],
    }
    json.dump(document, sys.stdout, indent=2, ensure_ascii=False)
    print()
    print(f"parts: {len(seen)} crates, {sum(is_ours(crates[key]) for key in seen)} of them ours", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
