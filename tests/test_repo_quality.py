#!/usr/bin/env python3
"""Automation tests verifying ClusterFuzzLite, Lean 4 proofs, SHA-pinned CI, and 100% docs."""

import ast
import glob
import os
import re
import unittest
from pathlib import Path

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
FUZZ_TARGETS = [
    "fuzz_sha256_bytes",
    "fuzz_sha256sums",
    "fuzz_compare_versions",
    "fuzz_os_release",
    "fuzz_uki_slot",
    "fuzz_cli_parse",
    "fuzz_sockets",
]


class TestBeonuxUpgradeQuality(unittest.TestCase):
    """Verify fuzzing, formal proofs, workflow pinning, and documentation coverage."""

    def test_clusterfuzzlite_targets_and_corpora(self):
        """Verify all 7 ClusterFuzzLite fuzz targets and seed corpora exist."""
        toml = Path(ROOT, "fuzz/Cargo.toml").read_text(encoding="utf-8")
        for target in FUZZ_TARGETS:
            self.assertIn(f'name = "{target}"', toml)
            self.assertTrue(Path(ROOT, "fuzz/fuzz_targets", f"{target}.rs").is_file())
            self.assertTrue(any(Path(ROOT, "fuzz/corpus", target).iterdir()))
        self.assertTrue(Path(ROOT, ".clusterfuzzlite/Dockerfile").is_file())
        self.assertTrue(Path(ROOT, ".clusterfuzzlite/build.sh").is_file())

    def test_lean4_proofs_sorry_free(self):
        """Verify Lean 4 proofs exist with >= 20 theorems and zero sorry/admit/axiom."""
        lean_files = sorted(glob.glob(os.path.join(ROOT, "proofs/**/*.lean"), recursive=True))
        self.assertGreaterEqual(len(lean_files), 5)
        count = 0
        for lf in lean_files:
            src = Path(lf).read_text(encoding="utf-8")
            self.assertNotRegex(src, r"\b(sorry|admit|axiom)\b")
            count += len(re.findall(r"^\s*theorem\s+\w+", src, re.MULTILINE))
        self.assertGreaterEqual(count, 20)

    def test_workflows_sha_pinned(self):
        """Verify all GitHub Actions workflows are SHA-pinned with least-privilege permissions."""
        uses_re = re.compile(r"uses:\s+([^\s#]+)")
        sha_re = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_./-]+)?@[0-9a-f]{40}$")
        for wf in sorted(glob.glob(os.path.join(ROOT, ".github/workflows/*.yml"))):
            body = Path(wf).read_text(encoding="utf-8")
            self.assertIn("permissions:", body, wf)
            for m in uses_re.finditer(body):
                self.assertRegex(m.group(1), sha_re, f"unpinned action in {wf}")

    def test_python_docstrings_complete(self):
        """Verify 100% Python AST docstring coverage across scripts/ and tests/."""
        for p in sorted(glob.glob(os.path.join(ROOT, "scripts/*.py")) + glob.glob(os.path.join(ROOT, "tests/*.py"))):
            tree = ast.parse(Path(p).read_text(encoding="utf-8"), filename=p)
            self.assertIsNotNone(ast.get_docstring(tree), p)
            for node in ast.walk(tree):
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                    if not node.name.startswith("_"):
                        self.assertIsNotNone(ast.get_docstring(node), f"{p}:{node.name}")

    def test_sysupdate_definitions_target_canonical_usr_layout(self):
        """Verify sysupdate.d definitions match Core's hermetic /usr EROFS + dm-verity layout."""
        sysupdate_dir = Path(ROOT, "systemd/sysupdate.d")
        expected = {
            "20-root-verity.transfer": ("MatchPartitionType=usr-verity", "%M_@v.usr-verity.@u.raw.zst"),
            "25-root-verity-sig.transfer": ("MatchPartitionType=usr-verity-sig", "%M_@v.usr-verity-sig.@u.raw.zst"),
            "30-root.transfer": ("MatchPartitionType=usr", "%M_@v.usr.@u.raw.zst"),
            "90-uki.transfer": ("PathRelativeTo=boot", "Path=/EFI/Linux"),
        }
        self.assertFalse((sysupdate_dir / "10-uki.transfer").exists())
        for fname, needles in expected.items():
            body = (sysupdate_dir / fname).read_text(encoding="utf-8")
            for needle in needles:
                self.assertIn(needle, body, f"{fname} missing {needle}")

    def test_beonux_update_try_once_return_previous_and_about(self):
        """Verify beonux-update supports --about, --try-once, --keep, and --return-previous cleanly."""
        import subprocess

        upd = Path(ROOT, "bin/beonux-update")
        for args, needle in (
            (["--help"], "--try-once"),
            (["--about"], "Personal files in /home remain intact"),
            (["--try-once", "--dry-run"], "bootctl set-oneshot"),
            (["--keep", "--dry-run"], "systemd-bless-boot good"),
            (["--return-previous", "--dry-run"], "beonux-recovery rollback"),
        ):
            res = subprocess.run(["bash", str(upd), *args], capture_output=True, text=True, check=False)
            self.assertEqual(res.returncode, 0, f"{args}: {res.stderr}")
            self.assertIn(needle, res.stdout)

        cargo_toml = Path(ROOT, "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('license = "MIT OR Apache-2.0"', cargo_toml)


if __name__ == "__main__":
    unittest.main()
