# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""scripts/cyclonedx.py: the second list of parts says what the first one says."""

import contextlib
import copy
import importlib.util
import io
import json
import runpy
import sys
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/cyclonedx.py"
SPEC = importlib.util.spec_from_file_location("cyclonedx", SCRIPT)
cyclonedx = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(cyclonedx)


def crate(name, **more):
    """A package as scripts/sbom.py describes it."""
    return {"SPDXID": f"SPDXRef-{name}", "name": name, "versionInfo": "1.0.0", **more}


def relation(first, kind, second):
    """Who has to do with whom."""
    names = ["SPDXRef-" + name for name in (first, second)]
    return {"spdxElementId": names[0], "relationshipType": kind, "relatedSpdxElement": names[1]}


CRATES = {
    "SPDXID": "SPDXRef-DOCUMENT",
    "documentNamespace": "https://example.org/parts/1",
    "creationInfo": {"created": "2026-12-31T09:47:01Z"},
    "packages": [
        crate("app", downloadLocation="git+https://example.org/app", licenseConcluded="GPL-3.0-or-later"),
        crate(
            "used",
            downloadLocation="https://example.org/used.crate",
            licenseConcluded="NOASSERTION",
            licenseDeclared="MIT OR Apache-2.0",
            checksums=[{"algorithm": "SHA256", "checksumValue": "ab"}, {"algorithm": "ADLER32", "checksumValue": "cd"}],
            externalRefs=[
                {"referenceType": "cpe23Type", "referenceLocator": "cpe:2.3:a"},
                {"referenceType": "purl", "referenceLocator": "pkg:cargo/used@1.0.0"},
            ],
        ),
        crate("builder", downloadLocation="NOASSERTION", licenseConcluded="NONE"),
        crate("helper"),
        crate("both"),
    ],
    "relationships": [
        relation("DOCUMENT", "DESCRIBES", "app"),
        relation("used", "DEPENDENCY_OF", "app"),
        relation("used", "BUILD_DEPENDENCY_OF", "app"),
        relation("builder", "BUILD_DEPENDENCY_OF", "app"),
        relation("helper", "DEPENDENCY_OF", "builder"),
        relation("both", "DEPENDENCY_OF", "builder"),
        relation("used", "DEPENDS_ON", "both"),
        relation("used", "DEPENDS_ON", "app"),
        relation("used", "VARIANT_OF", "helper"),
    ],
}
FILES = {
    "SPDXID": "SPDXRef-DOCUMENT",
    "documentNamespace": "https://example.org/files/1",
    "creationInfo": {"created": "2026-01-01T00:00:00Z"},
    "files": [{"SPDXID": "SPDXRef-File-1", "fileName": "a", "checksums": [{"algorithm": "SHA1", "checksumValue": "ef"}]}],
}


class TestCycloneDx(unittest.TestCase):
    """Both lists, side by side."""

    def setUp(self):
        """The list of a program with five crates."""
        self.list = cyclonedx.convert(CRATES, "app", "1.0.0")
        self.parts = {part["name"]: part for part in self.list["components"]}

    def test_a_part_keeps_what_is_known_of_it(self):
        """Its licence, its checksum, its place and its address in the world of packages."""
        self.assertEqual(
            self.parts["used"],
            {
                "type": "library",
                "bom-ref": "SPDXRef-used",
                "name": "used",
                "version": "1.0.0",
                "scope": "required",
                "hashes": [{"alg": "SHA-256", "content": "ab"}],
                "licenses": [{"expression": "MIT OR Apache-2.0"}],
                "purl": "pkg:cargo/used@1.0.0",
                "externalReferences": [{"type": "distribution", "url": "https://example.org/used.crate"}],
            },
        )
        self.assertEqual(self.parts["app"]["externalReferences"], [{"type": "vcs", "url": "https://example.org/app"}])

    def test_what_nobody_knows_is_left_out(self):
        """CycloneDX has no word for it, and an empty one would be a lie."""
        self.assertEqual(set(self.parts["builder"]), {"type", "bom-ref", "name", "version", "scope"})

    def test_a_part_that_only_builds_is_not_in_the_release(self):
        """What it needs itself is not either, unless the program needs it too."""
        scopes = {name: part["scope"] for name, part in self.parts.items()}
        inside, outside = "required", "excluded"
        self.assertEqual(scopes, {"app": inside, "used": inside, "both": inside, "builder": outside, "helper": outside})

    def test_who_needs_whom_is_told_from_the_release_down(self):
        """Each part has a line, also one that needs nothing, and a circle ends."""
        ways = {entry["ref"]: entry["dependsOn"] for entry in self.list["dependencies"]}
        self.assertEqual(ways["app@1.0.0"], ["SPDXRef-app"])
        self.assertEqual(ways["SPDXRef-app"], ["SPDXRef-builder", "SPDXRef-used"])
        self.assertEqual(ways["SPDXRef-used"], ["SPDXRef-app", "SPDXRef-both"])
        self.assertEqual(ways["SPDXRef-helper"], [])
        self.assertEqual(len(ways), 6)

    def test_packages_without_relations_belong_to_the_release(self):
        """A list that says nothing about who needs whom still names its parts."""
        alone = {**CRATES, "relationships": []}
        found = cyclonedx.convert(alone, "app", "1.0.0")
        self.assertEqual({part["scope"] for part in found["components"]}, {"required"})
        self.assertEqual(len(next(way for way in found["dependencies"] if way["ref"] == "app@1.0.0")["dependsOn"]), 5)

    def test_a_list_of_files_stays_one(self):
        """Repositories without packages name their files."""
        found = cyclonedx.convert(FILES, "tools", "0.0.1")
        entry = {"type": "file", "bom-ref": "SPDXRef-File-1", "name": "a", "hashes": [{"alg": "SHA-1", "content": "ef"}]}
        self.assertEqual(found["components"], [entry])
        self.assertEqual(found["metadata"]["component"]["name"], "tools")

    def test_the_same_list_gives_the_same_bytes_and_another_one_another_number(self):
        """The number of the document changes with what is in it, and with nothing else."""
        self.assertEqual(self.list, cyclonedx.convert(copy.deepcopy(CRATES), "app", "1.0.0"))
        newer, fewer = copy.deepcopy(CRATES), {**CRATES, "relationships": CRATES["relationships"][:3]}
        newer["packages"][1]["versionInfo"] = "1.0.1"
        moved = {**CRATES, "documentNamespace": "https://example.org/parts/2"}
        others = [(CRATES, "app", "1.0.1"), (newer, "app", "1.0.0"), (fewer, "app", "1.0.0"), (moved, "app", "1.0.0")]
        numbers = {cyclonedx.convert(*other)["serialNumber"] for other in others} | {self.list["serialNumber"]}
        self.assertEqual(len(numbers), 5)
        for number in numbers:
            self.assertRegex(number, r"^urn:uuid:[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$")

    def test_it_reads_one_list_and_writes_the_other(self):
        """As scripts/release.sh calls it, and with an answer for a wrong call."""
        for words, code in ((["app", "1.0.0"], 0), ([], 2)):
            out, told = io.StringIO(), io.StringIO()
            called = mock.patch.object(sys, "argv", ["cyclonedx.py", *words])
            given = mock.patch.object(sys, "stdin", io.StringIO(json.dumps(CRATES)))
            with called, given, contextlib.redirect_stdout(out), contextlib.redirect_stderr(told):
                with self.assertRaises(SystemExit) as end:
                    runpy.run_path(str(SCRIPT), run_name="__main__")
            self.assertEqual(end.exception.code, code)
            self.assertEqual(json.loads(out.getvalue() or "null"), None if code else self.list)
            self.assertEqual(bool(told.getvalue()), bool(code))


if __name__ == "__main__":
    unittest.main()
