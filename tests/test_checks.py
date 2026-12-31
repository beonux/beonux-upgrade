"""The check scripts accept this repository, and name each fault in a broken copy of it."""

import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIGURE = """```mermaid
flowchart TB
  A --> B
```

Figure 1. A picture.

Legend: a line is a step.

Terms & units: none.
"""

SHELL = '''#!/usr/bin/env bash
# It's a comment with an odd mark.
say() {
    cat <<'END'
echo this is text
END
}
size="$(sed 's/"//g' <<< '"4"')"  # a mark in marks
if [ "$size" = 4 ]; then
    say \\" \\
        more
else
    echo never
fi
python3 -c '
print("a # b", end="")
' &&
    echo one
names=(
    first
    second
)
case "$size" in
    4)
        for name in "${names[@]}"; do echo "${#name}"; done
        ;;
    *) echo never ;;
esac
'''


class TestChecks(unittest.TestCase):
    """Each test starts from a copy of the files that the checks read."""

    def setUp(self) -> None:
        """Copy the files in Git, without the large ones."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.copy = Path(folder.name)
        listed = subprocess.check_output(
            ["git", "ls-files", "-z"], cwd=ROOT, text=True
        )
        for name in filter(None, listed.split("\0")):
            source, target = ROOT / name, self.copy / name
            if source.is_file():
                target.parent.mkdir(parents=True, exist_ok=True)
                target.touch()
                if source.suffix in {".md", ""} and source.stat().st_size < 1 << 20:
                    shutil.copy(source, target)

    def check(self, name: str) -> str:
        """Run one check in the copy, and return what it complains about."""
        done = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / name)],
            cwd=self.copy,
            capture_output=True,
            text=True,
        )
        self.assertEqual(done.returncode == 0, not done.stderr, done.stderr)
        return done.stderr

    def change(self, name: str, old: str, new: str) -> None:
        """Replace the first place that matches, which must be there."""
        path = self.copy / name
        text, count = re.subn(old, new, path.read_text(encoding="utf-8"), count=1)
        self.assertEqual(count, 1, old)
        path.write_text(text, encoding="utf-8")

    def complains(self, check: str, name: str, old: str, new: str, words: str) -> None:
        """Make one fault, see it named, and mend it."""
        before = (self.copy / name).read_text(encoding="utf-8")
        self.change(name, old, new)
        self.assertIn(words, self.check(check))
        (self.copy / name).write_text(before, encoding="utf-8")

    def test_each_fault_of_a_diagram_is_told(self) -> None:
        """Every fault that the diagram standard names is found."""
        page = self.copy / "docs" / "drawing.md"
        page.parent.mkdir(exist_ok=True)
        page.write_text(FIGURE, encoding="utf-8")
        self.assertEqual(self.check("check-diagrams.py"), "")
        for old, new, words in (
            ("flowchart TB", "pie", "is not a kind"),
            ("A --> B", "style A stroke-dasharray:5", "dashed border"),
            ("Legend:", "Key:", "lacks 'Legend:'"),
            (r"A --> B\n```", "A --> B", "has no end"),
            ("a line is a step", "┌┐", "drawn with characters"),
        ):
            self.complains("check-diagrams.py", "docs/drawing.md", old, new, words)
        self.complains("check-diagrams.py", ".standards-version", "v", "", "needs a release")

    def test_each_fault_of_a_readme_is_told(self) -> None:
        """Every fault that the README check knows is found."""
        page = re.search(r'"(docs/\w+\.md)"', (ROOT / "scripts/check-readme.py").read_text(encoding="utf-8"))
        guide = page[1] if page else "DEVELOPMENT.md"
        self.change(guide, r"\Z", "[a](https://beonux.com)")
        self.assertEqual(self.check("check-readme.py"), "")
        for name, old, new, words in (
            ("README.md", "## Install", "## Setup", "heading order"),
            ("README.md", r"\Z", "{{NAME}}", "Unfilled"),
            ("README.md", r"\Z", "[a](#nowhere)", "Missing README"),
            ("README.md", r"\Z", "<img >", "Check logo"),
            ("README.md", "https://cloudcdn.pro/", "https://elsewhere.example/", "Unexpected image"),
            ("README.md", "demo-1200-", "demo-", "desktop tour"),
            (guide, r"\Z", "[a](nowhere.md)", "Missing link"),
        ):
            if words in (ROOT / "scripts/check-readme.py").read_text(encoding="utf-8"):
                self.complains("check-readme.py", name, old, new, words)

    def test_the_two_reports_run_by_themselves(self) -> None:
        """The two reports end well when they are started by themselves."""
        names = ("check_versions.py", "sbom.py")
        for path in filter(Path.is_file, (ROOT / "scripts" / name for name in names)):
            done = subprocess.run(
                [sys.executable, str(path)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(done.returncode, 0, done.stderr)

    def test_coverage_finds_a_line_that_never_runs(self) -> None:
        """A program that a test starts is measured, and one line that never runs is a fault."""
        for name, text in (
            ("tool", "#!/usr/bin/env python3\nimport sys\ndef more():\n    return 1\nprint(len(sys.argv))\n"),
            ("tests/test_tool.py", "import subprocess, sys, unittest\nclass T(unittest.TestCase):\n"
             "    def test_it(self):\n        subprocess.run([sys.executable, 'tool'], check=True)\n"),
        ):
            path = self.copy / "small" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        small = str(self.copy / "small")
        subprocess.run(["git", "init", "-q", small], check=True)
        subprocess.run(["git", "-C", small, "add", "."], check=True)
        for floor, status in (("100", 1), ("70", 0)):
            done = subprocess.run([sys.executable, str(ROOT / "scripts/coverage.py"), floor, small],
                                  capture_output=True, text=True)
            self.assertEqual(done.returncode, status, done.stderr)
            self.assertIn("tool: 1 of 4 lines never run: [4]", done.stdout)

    def test_coverage_finds_a_shell_line_that_never_runs(self) -> None:
        """A command counts once, however many lines it takes. Words that only hold others together do not count."""
        (self.copy / "small/tests").mkdir(parents=True)
        (self.copy / "small/tool").write_text(SHELL, encoding="utf-8")
        (self.copy / "small/tests/test_tool.py").write_text(
            "import subprocess, unittest\nclass T(unittest.TestCase):\n"
            "    def test_it(self):\n        subprocess.run(['bash', 'tool'], check=True)\n", encoding="utf-8")
        small = str(self.copy / "small")
        subprocess.run(["git", "init", "-q", small], check=True)
        subprocess.run(["git", "-C", small, "add", "."], check=True)
        done = subprocess.run([sys.executable, str(ROOT / "scripts/coverage.py"), "100", small], capture_output=True, text=True)
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("tool: 2 of 10 lines never run: [13, 27]", done.stdout)
