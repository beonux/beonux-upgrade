"""The check for unsafe code finds each way around the rule, and lets a good repository pass."""

import contextlib
import io
import json
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

CHECK = Path(__file__).resolve().parents[1] / "scripts/check_unsafe.py"
GOOD = "#![forbid(unsafe_code)]\n#![warn(missing_docs)]\n"
CALL = "// SAFETY: it reads nothing.\nunsafe { getpid() }\n"


class UnsafeCodeTests(unittest.TestCase):
    """Each test makes a small repository with one crate and asks the check about it."""

    def ask(self, files, *named):
        """The end and the words of the check for these files. Git and Cargo are stand-ins."""
        with tempfile.TemporaryDirectory() as made:
            folder = Path(made).resolve()
            (folder / "src").mkdir()
            (folder / "Cargo.toml").write_text("", encoding="utf-8")
            for name, text in files.items():
                (folder / name).write_text(text, encoding="utf-8")
            package = {
                "manifest_path": str(folder / "Cargo.toml"),
                "targets": [{"src_path": str(folder / "src/lib.rs")}],
            }

            def answer(words, **_):
                """Say what Git or Cargo would say."""
                told = json.dumps({"packages": [package]})
                if words[0] == "git":
                    told = "\0".join([*files, "src/deleted.rs", ""])
                return subprocess.CompletedProcess(words, 0, told.encode())

            said = io.StringIO()
            with (
                mock.patch.object(subprocess, "run", answer),
                mock.patch.object(sys, "argv", [str(CHECK), *named]),
                contextlib.chdir(folder),
                contextlib.redirect_stdout(said),
                self.assertRaises(SystemExit) as end,
            ):
                runpy.run_path(str(CHECK), run_name="__main__")
            return end.exception.code, said.getvalue().strip()

    def test_a_crate_with_both_lines_passes(self):
        """The word in a comment or in a text is no code."""
        text = GOOD + '// unsafe\nconst A: &str = "unsafe";\n'
        told = self.ask({"src/lib.rs": text})
        self.assertEqual(told, (0, "unsafe code: 0 named files, no other"))

    def test_a_crate_without_the_lines_is_named(self):
        """Both of them are missed."""
        end, told = self.ask({"src/lib.rs": ""})
        self.assertEqual(end, 1)
        self.assertIn("src/lib.rs: no #![forbid(unsafe_code)]", told)
        self.assertIn("src/lib.rs: no #![warn(missing_docs)]", told)

    def test_unsafe_code_passes_only_in_a_named_file(self):
        """And its crate may then deny it, which is weaker than to forbid it."""
        files = {
            "src/lib.rs": GOOD.replace("forbid", "deny"),
            "src/calls.rs": CALL,
        }
        self.assertEqual(self.ask(files, "src/calls.rs")[0], 0)
        end, told = self.ask(files)
        self.assertEqual(end, 1)
        self.assertIn("src/calls.rs: unsafe code", told)
        self.assertIn("src/lib.rs: no #![forbid(unsafe_code)]", told)

    def test_a_named_file_says_why_and_is_still_needed(self):
        """One without a reason, one without such code and one that is gone are faults."""
        lib = {"src/lib.rs": GOOD.replace("forbid", "deny")}
        bare = {**lib, "src/calls.rs": CALL.split("\n", 1)[1]}
        self.assertIn("does not say why", self.ask(bare, "src/calls.rs")[1])
        idle = {**lib, "src/calls.rs": "fn idle() {}\n"}
        self.assertIn("holds no unsafe code", self.ask(idle, "src/calls.rs")[1])
        self.assertIn("is not there", self.ask(lib, "src/calls.rs")[1])


if __name__ == "__main__":
    unittest.main()
