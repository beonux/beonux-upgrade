"""The check of the pages names each command that a program does not know, and runs none of them."""

import contextlib
import importlib.util
import io
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("check_snippets", ROOT / "scripts/check_snippets.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

PAGE = """Use `thing look` often.

```sh
sudo thing look --deep=3 /tmp   # a word
thing -e other --flag
make build PREFIX=/usr
git clone somewhere
```

```text
thing is text here
```
"""


class SnippetTests(unittest.TestCase):
    """One program with one command, and two pages."""

    def run_check(self, page: str = PAGE):
        """The check for this README, with what it said."""
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as name, contextlib.redirect_stdout(said):
            folder = Path(name)
            (folder / "docs").mkdir()
            (folder / "README.md").write_text(page, encoding="utf-8")
            (folder / "docs/USER-MANUAL.md").write_text("Nothing here.\n", encoding="utf-8")
            (folder / "Makefile").write_text("build:\n\ttrue\n", encoding="utf-8")
            words = ["check", "thing=echo look -e", "thing=echo --deep"]
            with mock.patch.object(CHECK, "ROOT", folder), mock.patch("sys.argv", words):
                return CHECK.main(), said.getvalue()

    def test_known_commands_are_counted(self):
        """Two outputs of one program are read together, and other programs are left alone."""
        self.assertEqual(self.run_check(), (0, "commands on the pages: 5 looked at, all known\n"))

    def test_each_unknown_command_is_named_with_its_line(self):
        """A command, an option, a target of make, and a line that is not whole."""
        for good, bad, said in (
            ("`thing look`", "`thing see`", "README.md:1: thing does not know see"),
            ("--deep=3", "--far=3", "README.md:4: thing does not know --far"),
            ("make build", "make all", "README.md:6: make does not know all"),
            ("git clone", "git 'clone", "README.md:7: is not a whole command"),
        ):
            self.assertIn(good, PAGE)
            self.assertEqual(self.run_check(PAGE.replace(good, bad)), (1, said + "\n"))

    def test_the_command_line_without_a_program_says_how(self):
        """Status 2 is for a wrong question."""
        said = io.StringIO()
        with contextlib.redirect_stderr(said), mock.patch("sys.argv", ["check"]), self.assertRaises(SystemExit) as end:
            runpy.run_path(str(ROOT / "scripts/check_snippets.py"), run_name="__main__")
        self.assertEqual(end.exception.code, 2)
        self.assertIn("NAME=COMMAND", said.getvalue())


if __name__ == "__main__":
    unittest.main()
