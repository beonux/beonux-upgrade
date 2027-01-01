# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""The text beside a release has the parts that the standard asks for, in their order."""

import contextlib
import importlib.util
import io
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/release_notes.py"
SPEC = importlib.util.spec_from_file_location("release_notes", SCRIPT)
NOTES = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(NOTES)

TOP = "# Changelog\n\n## [{}] - 2027-01-01\n\n### Highlights\n\n"
TWO = "* **Fast**: it is quick.\n* **Safe**: it is signed.\n\n### Changes\n\n- One.\n\n## [0.0.1] - before\n"
SAID = "<!-- by GitHub -->\n## What's Changed\n* One by @a in https://a.example/1\n\n**Full Changelog**: https://a.example/c\n"


class NotesTests(unittest.TestCase):
    """One changelog, one file and what GitHub says."""

    def notes(self, changelog: str, *generated: str) -> str:
        """The text for version 0.0.2, from the command line."""
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as name, contextlib.chdir(name), contextlib.redirect_stdout(said):
            Path("CHANGELOG.md").write_text(changelog, encoding="utf-8")
            Path("files").mkdir()
            Path("files/SHA256SUMS").write_text("abc  a.tar.gz\n", encoding="utf-8")
            words = ["release_notes.py", "tool", "0.0.2"]
            for text in generated:
                Path("said.md").write_text(text, encoding="utf-8")
                words.append("said.md")
            with mock.patch("sys.argv", words), mock.patch.dict(os.environ, DIST="files"):
                runpy.run_path(str(SCRIPT), run_name="__main__")
        return said.getvalue()

    def test_a_release_has_every_part_in_order(self) -> None:
        """Highlights, what GitHub counts, checksums and the link, without the comment of GitHub."""
        text = self.notes(TOP.format("0.0.2") + TWO, SAID)
        parts = ["## Highlights ⭐️", "* **Fast**: it", "## What's Changed", "* One by @a", "## Checksums",
                 "SHA-256 of every asset attached to this release:", "```text\nabc  a.tar.gz\n```",
                 "**Full Changelog**: https://a.example/c\n"]
        self.assertEqual(sorted(map(text.index, parts)), [text.index(part) for part in parts])
        self.assertNotIn("<!--", text)
        self.assertNotIn("- One.", text)

    def test_a_trial_says_that_it_is_one(self) -> None:
        """It may take what has no version yet. A release may not."""
        self.assertIn("a trial of tool 0.0.2", self.notes(TOP.format("Unreleased") + TWO))
        with self.assertRaisesRegex(SystemExit, "0.0.2 has (0 highlights|no day)"):
            self.notes(TOP.format("Unreleased") + TWO, SAID)

    def test_a_release_without_its_day_is_refused(self) -> None:
        """The heading says Unreleased until the last commit. A trial may run before that."""
        early = TOP.format("0.0.2").replace("2027-01-01", "Unreleased") + TWO
        with self.assertRaisesRegex(SystemExit, "the heading of 0.0.2 has no day"):
            self.notes(early, SAID)
        self.assertIn("a trial of tool 0.0.2", self.notes(early))

    def test_one_highlight_or_five_stop_the_release(self) -> None:
        """The standard asks for two to four."""
        for count in (1, 5):
            with self.assertRaisesRegex(SystemExit, f"has {count} highlights"):
                self.notes(TOP.format("0.0.2") + "* **A**: b.\n" * count, SAID)


if __name__ == "__main__":
    unittest.main()
