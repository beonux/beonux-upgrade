# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""The files of a release, and the trial of the package with stand-ins for the programs of Arch Linux."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAME = "beonux-upgrade"


def folder_of(folder: Path, **programs: str) -> str:
    """A search path that finds these stand-ins first."""
    folder.mkdir(parents=True)
    for name, body in programs.items():
        path = folder / name
        path.write_text(f"#!/bin/sh\n{body}\n", encoding="utf-8")
        path.chmod(0o755)
    return f"{folder}:{os.environ['PATH']}"


def run(*words: str, script: Path, **more: str) -> subprocess.CompletedProcess[str]:
    """Run a shell program with what the system tells it."""
    return subprocess.run(["bash", str(script), *words], capture_output=True, text=True, env=os.environ | more, check=False)


class TestRelease(unittest.TestCase):
    """What the two programs of a release do on this computer."""

    def setUp(self) -> None:
        """A folder for the files, with the source of this commit in it."""
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.dist = self.root / "dist"
        self.make("source")

    def make(self, part: str) -> subprocess.CompletedProcess[str]:
        """Write one part of the release."""
        return run(NAME, part, script=ROOT / "scripts/release.sh", DIST=str(self.dist))

    def test_the_checksums_fit_the_files_and_the_recipe(self) -> None:
        """Five files, and the recipe has the checksums of its two."""
        said = self.make("sums")
        self.assertEqual(said.returncode, 0, said.stderr)
        sums = dict(reversed(line.split()) for line in (self.dist / "SHA256SUMS").read_text().splitlines())
        self.assertEqual(sorted(sums), ["PKGBUILD", f"{NAME}-0.0.1-crates.tar.gz", f"{NAME}-0.0.1.cdx.json", f"{NAME}-0.0.1.spdx.json", f"{NAME}-0.0.1.tar.gz"])
        source, crates = sums[f"{NAME}-0.0.1.tar.gz"], sums[f"{NAME}-0.0.1-crates.tar.gz"]
        self.assertIn(f"sha256sums=('{source}' '{crates}')", (self.dist / "PKGBUILD").read_text())

    def test_the_notes_are_those_of_this_version(self) -> None:
        """The highlights of the changelog beside the checksums. A part that is not there is an error."""
        self.make("sums")
        said = self.make("notes").stdout
        self.assertIn("* **", said)
        self.assertIn("  PKGBUILD\n", said)
        self.assertNotIn("## [", said)
        self.assertEqual(self.make("nothing").returncode, 2)

    def test_a_package_that_stays_is_found(self) -> None:
        """The program answers after it was taken away, or it does not."""
        self.make("sums")
        conf = self.root / "pacman.conf"
        conf.write_text("[options]\nNoExtract = usr/share/man/*\n", encoding="utf-8")
        for status, words in ((0, "taken away"), (1, "left something behind")):
            folder = self.root / f"bin{status}"
            gone = f'case "$1" in -Rn) [ {status} = 1 ] || rm "{folder}/tool" ;; esac'
            programs = folder_of(folder, pacman=gone, chown="true", runuser=f"touch {NAME}-0.0.1-1-any.pkg.tar.zst",
                                 tool="echo tool 0.0.1")
            said = run(str(self.dist), NAME, "0.0.1", "tool", script=ROOT / "scripts/try_package.sh", PATH=programs,
                       PACMAN_CONF=str(conf))
            self.assertEqual(said.returncode, status, said.stderr)
            self.assertIn(words, said.stdout + said.stderr)
