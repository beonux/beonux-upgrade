# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""The list of parts of a release, and the page that gives the reason of each dependency."""

import contextlib
import io
import json
import os
import runpy
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]


def told(script: str) -> tuple[object, str]:
    """How a script ends that is started by itself, and what it prints."""
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
        try:
            runpy.run_path(str(ROOT / "scripts" / script), run_name="__main__")
        except SystemExit as end:
            return end.code, out.getvalue()
    raise AssertionError("a script ends with a status")


class TestPartsOfRelease(unittest.TestCase):
    """What a release says is in it."""

    def test_every_crate_of_the_lock_file_is_a_part(self) -> None:
        """The same bytes twice, our own two crates, and nothing that only a test uses."""
        with mock.patch.dict(os.environ, {"SOURCE_DATE_EPOCH": "0"}):
            status, said = told("sbom.py")
            self.assertEqual((status, said), told("sbom.py"))
        self.assertEqual(status, 0)
        listed = json.loads(said)
        parts = {part["name"]: part for part in listed["packages"]}
        self.assertEqual(listed["creationInfo"]["created"], "1970-01-01T00:00:00Z")
        self.assertEqual(set(parts), {"beonux-upgrade", "beonux-decisions"})
        for part in parts.values():
            self.assertIn("github.com/beonux/", part["downloadLocation"])

    def test_a_crate_of_somebody_else_has_its_place_and_checksum(self) -> None:
        """There is none today. Two that need the same one name it once."""
        parts = runpy.run_path(str(ROOT / "scripts/sbom.py"))
        needs = [{"pkg": "c", "dep_kinds": [{"kind": None}]}]
        nodes = [{"id": "a", "deps": needs}, {"id": "b", "deps": needs}, {"id": "c", "deps": []}]
        seen, _ = parts["needed_by"]({"workspace_members": ["a", "b"], "resolve": {"nodes": nodes}})
        self.assertEqual(seen, ["a", "b", "c"])
        crate = {"name": "c", "version": "1.0.0", "license": "MIT/Apache-2.0", "source": "registry+x"}
        entry = parts["describe"](crate, "SPDXRef-c", "", {("c", "1.0.0"): "0" * 64})
        self.assertEqual(entry["downloadLocation"], "https://crates.io/api/v1/crates/c/1.0.0/download")
        self.assertEqual(entry["checksums"][0]["checksumValue"], "0" * 64)


class TestInventory(unittest.TestCase):
    """Every direct dependency has its reason."""

    def setUp(self) -> None:
        """The check as a table of its names."""
        self.check = runpy.run_path(str(ROOT / "scripts/check_inventory.py"))

    def test_each_kind_of_dependency_is_found(self) -> None:
        """Crates of others, actions, programs and images; not our own crates, and no option."""
        used = self.check["used_by"]({
            "Cargo.toml": '[dependencies]\ngtk = { package = "gtk4" }\nours = { path = "x" }\n'
                          '[target.x.dev-dependencies]\nlibc = "1"\n',
            ".github/workflows/ci.yml": "- uses: actions/checkout@1\n- run: cargo install --locked one --version =1\n"
                                        "- run: docker run debian:trixie@sha256:0\n",
            ".devcontainer/Dockerfile": "FROM ubuntu:26.04@sha256:0\nRUN cargo install --git https://a.b/c two \\\n  --rev abc\n",
            "other.yml": "uses: nobody/nothing@1",
        })
        self.assertEqual(used, {"gtk4", "libc", "actions/checkout", "one", "debian", "ubuntu", "two"})

    def test_each_difference_with_the_page_is_named(self) -> None:
        """One without a line, one that is gone and one without a reason."""
        page = "| `a` | 1 | It draws the window |\n| `b` | 1 | needed |\n"
        self.assertEqual(self.check["faults_in"](page, {"a", "c"}), [
            "c has no line in docs/DEPENDENCIES.md", "b is in docs/DEPENDENCIES.md, and nothing uses it", "b has no reason",
        ])

    def test_the_page_of_this_repository_is_whole(self) -> None:
        """The check passes when it is started by itself."""
        status, said = told("check_inventory.py")
        self.assertEqual(status, 0, said)
