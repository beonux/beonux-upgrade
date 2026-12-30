"""scripts/check_names.py: the names of functions and tests follow section 18 of the standards."""
import contextlib
import importlib.util
import io
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/check_names.py"
SPEC = importlib.util.spec_from_file_location("check_names", SCRIPT)
check_names = importlib.util.module_from_spec(SPEC)
sys.modules["check_names"] = check_names
SPEC.loader.exec_module(check_names)

WRONG = {
    "a.py": "def get_width(): ...\ndef Height(): ...\ndef handle(): ...\ndef load_cfg(): ...\ndef test_it(): ...\n",
    "b.rs": "impl Drop for A {\n    fn x() {}\n}\n#[test]\nfn it_should_be_so() {}\n"
    "#[test]\nfn a_test_that_is_here() {}\n",
    "c.mjs": "const cut = (a) => a;\ntest('a test that is here', f)\n",
    "d.rs": "#[test]\nfn a_test_that_is_here() {}\n",
    "tool": "#!/bin/sh\nx() {\n",
    "upstream/e.py": "def x(): ...\n",
    "notes.txt": "def x(): ...\n",
}
SAID = """a.py:1: get_width: leave out "get" and name the result
a.py:2: Height: use the case of the language
a.py:3: handle: say what it returns or does
a.py:4: load_cfg: write "cfg" as a whole word
a.py:5: test_it: say in at least three words what is true when it passes
b.rs:5: it_should_be_so: leave out "should" and say what happens
d.rs:2: a_test_that_is_here: this test name is already at b.rs:7
tool:2: x: say what it returns or does
"""


class TestNames(unittest.TestCase):
    """What the check says about a folder of Git."""

    def answer(self, files, *words):
        """The exit status and the words of the check for these files."""
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as folder:
            for name, text in files.items():
                path = Path(folder, name)
                path.parent.mkdir(exist_ok=True)
                path.write_text(text, encoding="utf-8")
            subprocess.run(["git", "init", "-q", folder], check=True)
            subprocess.run(["git", "-C", folder, "add", "."], check=True)
            with contextlib.redirect_stdout(said):
                status = check_names.main([folder, *words])
        return status, said.getvalue()

    def test_each_wrong_name_is_told_with_its_place(self):
        """In every language, and nothing about a folder of somebody else."""
        status, said = self.answer(WRONG, "--upstream", "upstream")
        self.assertEqual((status, said), (1, SAID + "functions: 6, tests: 5, faults: 8\n"))

    def test_a_name_that_somebody_else_gave_may_stay(self):
        """When the comment above says who."""
        server = "class A:\n    # Name asked for by socketserver\n    def handle(self): ...\n"
        self.assertEqual(self.answer({"a.py": server})[0], 0)
        self.assertEqual(self.answer({"a.py": server.replace(" socketserver", "")})[0], 1)

    def test_the_names_here_pass_the_check(self):
        """Started as the gate starts it."""
        words = mock.patch.object(sys, "argv", ["check_names.py", str(SCRIPT.parents[1])])
        with words, contextlib.redirect_stdout(io.StringIO()) as said, self.assertRaises(SystemExit) as gone:
            runpy.run_path(str(SCRIPT), run_name="__main__")
        self.assertEqual(gone.exception.code, 0, said.getvalue())


if __name__ == "__main__":
    unittest.main()
