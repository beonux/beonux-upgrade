# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""The check for functions that are hard to read, in a small repository of its own.

The tool that measures is played by a script: a function has as many ways
through it as its name says, such as `ways_12`.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = f"""#!{sys.executable}
import json, re, sys
for name in sys.argv[5::2]:
    text = open(name, encoding="utf-8").read()
    def part(word):
        ways = int(word.rsplit("_", 1)[1])
        metrics = dict(cyclomatic=dict(sum=ways), cognitive=dict(sum=0), halstead=dict(difficulty=None), loc=dict(sloc=1))
        return dict(kind="function", name=word, metrics=metrics, spaces=[])
    if text.strip() and "SILENT" not in text:
        parts = [part(word) for word in re.findall(r"ways_\\d+", text)]
        print(json.dumps(dict(name=name, spaces=[dict(kind="class", spaces=parts)])))
    print()
"""


class ComplexityCheckTests(unittest.TestCase):
    """What the check says of a repository."""

    def setUp(self):
        """A repository with the check, and the tool in a folder of programs."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name, "repo")
        self.programs = Path(folder.name, "bin")
        (self.root / "scripts").mkdir(parents=True)
        self.programs.mkdir()
        (self.programs / "git").symlink_to(shutil.which("git"))
        tool = self.programs / "rust-code-analysis-cli"
        tool.write_text(TOOL, encoding="utf-8")
        tool.chmod(0o755)
        (self.root / "scripts/complexity_check.py").symlink_to(ROOT / "scripts/complexity_check.py")
        self.git("init", "-q")
        self.write("scripts/empty.py", "")

    def git(self, *words):
        """Run git in the small repository."""
        subprocess.run([shutil.which("git"), "-C", self.root, *words], check=True)

    def write(self, name, text):
        """A file that git knows."""
        (self.root / name).write_text(text, encoding="utf-8")
        self.git("add", "-A")

    def check(self, *words):
        """How the check ends, and what it says."""
        call = [sys.executable, self.root / "scripts/complexity_check.py", *words]
        env = {**os.environ, "PATH": str(self.programs)}
        ran = subprocess.run(call, capture_output=True, text=True, check=False, env=env)
        return ran.returncode, ran.stdout + ran.stderr

    def test_a_function_over_a_limit_is_named(self):
        """Ten ways are allowed. No file on the list is needed."""
        self.write("one.rs", "ways_10")
        self.assertEqual(self.check(), (0, "complexity: 3 files measured, 0 known over a limit\n"))
        self.write("one.rs", "ways_11")
        self.assertEqual(self.check(), (1, "one.rs::ways_11: cyclomatic=11 (limit 10)\n"))

    def test_what_is_on_the_list_may_not_get_worse(self):
        """The list keeps the words above it, and does not grow."""
        self.write("complexity-baseline.txt", "# Why.\n")
        self.write("one.rs", "ways_12\n" * 501)
        self.assertEqual(self.check("--update"), (0, "baseline: 2 over a limit\n"))
        lines = (self.root / "complexity-baseline.txt").read_text(encoding="utf-8").splitlines()
        self.assertEqual(lines, ["# Why.", "one.rs lines=501", "one.rs::ways_12 cyclomatic=12"])
        self.assertEqual(self.check()[0], 0)
        self.write("one.rs", "ways_12\n" * 502)
        self.assertEqual(self.check(), (1, "one.rs: lines=502 (limit 500)\n"))
        self.write("one.rs", "ways_12\nways_13\nways_14\n")
        self.assertEqual(self.check("--update"), (1, "the baseline may not grow\n"))

    def test_a_file_that_was_not_measured_stops_it(self):
        """It cannot be left out in silence. A file without a word has nothing to measure."""
        self.write("one.rs", "SILENT")
        self.assertEqual(self.check(), (1, "not measured: one.rs\n"))

    def test_a_missing_tool_is_named(self):
        """With the command that installs it."""
        (self.programs / "rust-code-analysis-cli").unlink()
        code, said = self.check()
        self.assertEqual(code, 1)
        self.assertIn("cargo install --locked rust-code-analysis-cli", said)


if __name__ == "__main__":
    unittest.main()
