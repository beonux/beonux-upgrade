"""The check of the completions finds what a file leaves out and what it makes up."""

import contextlib
import importlib.util
import io
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("check_completions", ROOT / "scripts/check_completions.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

SAID = "Usage: thing COMMAND\n  look [--all]\n      Look\n  -h, --help  Show this\n"
WHOLE = {
    "bash": ("thing.bash", "f() {\n    compgen -W 'look --all -h --help' -- x\n}\n"),
    "fish": ("thing.fish", "complete -c thing -a look\ncomplete -c thing -l all\ncomplete -c thing -s h -l help -d 'x'\n"),
    "zsh": ("_thing", "#compdef thing\n_arguments \\\n    '--all[x]' \\\n    '-h[x]' \\\n    '--help[x]' \\\n    '1:c:(look)'\n"),
}


class CompletionTests(unittest.TestCase):
    """Three shells and one help."""

    def faults(self, shell, change=lambda text: text):
        """What the check says of a file after this change."""
        name, text = WHOLE[shell]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / name
            path.write_text(change(text), encoding="utf-8")
            return CHECK.faults_in(shell, path, SAID)

    def test_a_whole_file_has_no_fault(self):
        """It has every option and every command, and its shell can read it."""
        for shell in WHOLE:
            self.assertEqual(self.faults(shell), [], shell)

    def test_an_option_or_a_command_that_differs_is_named(self):
        """One that is missing, one that is made up, and a command that is gone."""
        for shell in WHOLE:
            told = " ".join(self.faults(shell, lambda text: text.replace("all", "any").replace("look", "see")))
            for wanted in ("has no --all", "offers --any", "has no command look"):
                self.assertIn(wanted, told, shell)

    def run_whole(self, change=lambda text: text):
        """The check from its command line, for a program and three files in a folder of their own."""
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as name, contextlib.redirect_stdout(said):
            folder = Path(name)
            for file, text in WHOLE.values():
                (folder / file).write_text(change(text), encoding="utf-8")
            program = folder / "thing"
            program.write_text(f"#!/bin/sh\ncat <<'EOF'\n{SAID}EOF\n", encoding="utf-8")
            program.chmod(0o755)
            with mock.patch.object(CHECK, "FOLDER", folder), mock.patch("sys.argv", ["check", str(program)]):
                return CHECK.main(), said.getvalue()

    def test_the_whole_check_says_what_it_found(self):
        """Good files end well, and one fault is enough to fail."""
        code, said = self.run_whole()
        self.assertEqual((code, said.splitlines()[-1]), (0, "completions of thing: three shells offer what its help says"))
        code, said = self.run_whole(lambda text: text.replace("--all", "--any"))
        self.assertEqual(code, 1)
        self.assertIn("thing.bash has no --all", said)

    def test_a_shell_that_is_not_here_is_said(self):
        """Nobody believes that fish has read its file when there is no fish."""
        with mock.patch.object(CHECK.shutil, "which", return_value=None):
            code, said = self.run_whole()
        self.assertEqual(code, 0)
        self.assertIn("thing.fish: not read by fish, which is not here", said)

    def test_a_fault_ends_the_script_with_one(self):
        """Our own files, against a program of the same name whose help has another option."""
        name = next((ROOT / "completions").glob("*.bash")).stem
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(said):
            program = Path(folder) / name
            program.write_text("#!/bin/sh\necho --new-option\n", encoding="utf-8")
            program.chmod(0o755)
            with mock.patch("sys.argv", ["check", str(program)]), self.assertRaises(SystemExit) as end:
                runpy.run_path(str(ROOT / "scripts/check_completions.py"), run_name="__main__")
        self.assertEqual(end.exception.code, 1)
        self.assertIn(f"{name}.fish has no --new-option", said.getvalue())


if __name__ == "__main__":
    unittest.main()
