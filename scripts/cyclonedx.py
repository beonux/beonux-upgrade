#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Say the list of parts of a release in a second language: CycloneDX 1.6, in JSON.

scripts/sbom.py writes the list as SPDX, and this script reads that list only. So both name the same parts, with the
same licences and checksums. Some programs that look for known faults read one of them, and some the other.

A part that only builds the release, and is not in it, has the scope "excluded". What the first list does not know is
left out here, as CycloneDX has no word for it.

    scripts/cyclonedx.py NAME VERSION < NAME-VERSION.spdx.json > NAME-VERSION.cdx.json

The same list gives the same bytes: the number of the document is made from its contents.
"""

from __future__ import annotations

import json
import sys
import uuid

HASHES = {"SHA1": "SHA-1", "SHA256": "SHA-256", "SHA384": "SHA-384", "SHA512": "SHA-512", "MD5": "MD5"}
UNKNOWN = {None, "", "NOASSERTION", "NONE"}
BUILDS = "BUILD_DEPENDENCY_OF"


def hashes(part: dict) -> list[dict]:
    """The checksums of a part, with the names that CycloneDX has for them."""
    known = [entry for entry in part.get("checksums", []) if entry["algorithm"] in HASHES]
    return [{"alg": HASHES[entry["algorithm"]], "content": entry["checksumValue"]} for entry in known]


def address(part: dict) -> list[dict]:
    """Where the source of a part is."""
    place = part.get("downloadLocation")
    if place in UNKNOWN:
        return []
    kind = "vcs" if place.startswith("git+") else "distribution"
    return [{"type": kind, "url": place.removeprefix("git+")}]


def package(part: dict, runs: bool) -> dict:
    """The entry of a package."""
    licence = part.get("licenseConcluded")
    if licence in UNKNOWN:
        licence = part.get("licenseDeclared")
    purl = [entry["referenceLocator"] for entry in part.get("externalRefs", []) if entry["referenceType"] == "purl"]
    entry = {
        "type": "library",
        "bom-ref": part["SPDXID"],
        "name": part["name"],
        "version": part.get("versionInfo"),
        "scope": "required" if runs else "excluded",
        "hashes": hashes(part),
        "licenses": [] if licence in UNKNOWN else [{"expression": licence}],
        "purl": purl[0] if purl else None,
        "externalReferences": address(part),
    }
    return {key: value for key, value in entry.items() if value}


def file(part: dict) -> dict:
    """The entry of a file."""
    return {"type": "file", "bom-ref": part["SPDXID"], "name": part["fileName"], "hashes": hashes(part)}


def needs(document: dict) -> tuple[dict[str, set[str]], dict[str, set[str]]]:
    """What each part needs, and the share of it that is still there when the release runs."""
    every: dict[str, set[str]] = {}
    running: dict[str, set[str]] = {}
    for entry in document.get("relationships", []):
        first, kind, second = entry["spdxElementId"], entry["relationshipType"], entry["relatedSpdxElement"]
        if kind in {"DEPENDENCY_OF", BUILDS}:
            first, second = second, first
        elif kind not in {"DEPENDS_ON", "DESCRIBES", "CONTAINS"}:
            continue
        every.setdefault(first, set()).add(second)
        if kind != BUILDS:
            running.setdefault(first, set()).add(second)
    return every, running


def reached(start: str, ways: dict[str, set[str]]) -> set[str]:
    """Everything that these ways lead to."""
    seen, waiting = set(), [start]
    while waiting:
        here = waiting.pop()
        if here not in seen:
            seen.add(here)
            waiting.extend(ways.get(here, ()))
    return seen


def convert(document: dict, name: str, version: str) -> dict:
    """The whole document."""
    every, running = needs(document)
    release = f"{name}@{version}"
    top = document["SPDXID"]
    runs = reached(top, running)
    packages = document.get("packages", [])
    # Without a word on who needs whom, each package is taken for a part of the release.
    parts = [package(part, not running or part["SPDXID"] in runs) for part in packages]
    parts += [file(part) for part in document.get("files", [])]
    parts.sort(key=lambda part: part["bom-ref"])
    known = {part["bom-ref"] for part in parts}
    first = every.get(top) or {part["SPDXID"] for part in packages}
    ways = {release: first, **{ref: every.get(ref, set()) for ref in known}}
    about = {"type": "application", "bom-ref": release, "name": name, "version": version}
    tools = {"components": [{"type": "application", "name": "beonux-sbom", "version": version}]}
    said = {
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "serialNumber": document["documentNamespace"],
        "version": 1,
        "metadata": {"timestamp": document["creationInfo"]["created"], "tools": tools, "component": about},
        "components": parts,
        "dependencies": [{"ref": ref, "dependsOn": sorted(ways[ref] & known)} for ref in sorted(ways)],
    }
    return {**said, "serialNumber": f"urn:uuid:{uuid.uuid5(uuid.NAMESPACE_URL, json.dumps(said))}"}


def main(words: list[str]) -> int:
    """Read the SPDX list, and write the other one."""
    if len(words) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    json.dump(convert(json.load(sys.stdin), *words), sys.stdout, indent=2, ensure_ascii=False)
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
