#!/usr/bin/env python3
"""Automation tests verifying ClusterFuzzLite, SHA-pinned CI, and 100% docs."""

import ast
import glob
import os
import re
import subprocess
import tempfile
import tomllib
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
    """Verify fuzzing, workflow pinning, and documentation coverage."""

    def test_every_fuzz_target_has_its_corpus(self):
        """Verify all 7 ClusterFuzzLite fuzz targets and seed corpora exist."""
        toml = Path(ROOT, "fuzz/Cargo.toml").read_text(encoding="utf-8")
        for target in FUZZ_TARGETS:
            self.assertIn(f'name = "{target}"', toml)
            self.assertTrue(Path(ROOT, "fuzz/fuzz_targets", f"{target}.rs").is_file())
            self.assertTrue(any(Path(ROOT, "fuzz/corpus", target).iterdir()))
        self.assertTrue(Path(ROOT, ".clusterfuzzlite/Dockerfile").is_file())
        self.assertTrue(Path(ROOT, ".clusterfuzzlite/build.sh").is_file())

    def test_every_workflow_is_pinned(self):
        """Verify all GitHub Actions workflows are SHA-pinned with least-privilege permissions."""
        uses_re = re.compile(r"uses:\s+([^\s#]+)")
        sha_re = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_./-]+)?@[0-9a-f]{40}$")
        for wf in sorted(glob.glob(os.path.join(ROOT, ".github/workflows/*.yml"))):
            body = Path(wf).read_text(encoding="utf-8")
            self.assertIn("permissions:", body, wf)
            for m in uses_re.finditer(body):
                self.assertRegex(m.group(1), sha_re, f"unpinned action in {wf}")

    def test_every_python_function_has_a_docstring(self):
        """Verify 100% Python AST docstring coverage across scripts/ and tests/."""
        for p in sorted(glob.glob(os.path.join(ROOT, "scripts/*.py")) + glob.glob(os.path.join(ROOT, "tests/*.py"))):
            tree = ast.parse(Path(p).read_text(encoding="utf-8"), filename=p)
            self.assertIsNotNone(ast.get_docstring(tree), p)
            for node in ast.walk(tree):
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                    if not node.name.startswith("_"):
                        self.assertIsNotNone(ast.get_docstring(node), f"{p}:{node.name}")

    def test_an_update_writes_only_to_the_places_of_the_layout(self):
        """Verify sysupdate.d definitions match Core's hermetic /usr EROFS + dm-verity layout."""
        sysupdate_dir = Path(ROOT, "systemd/sysupdate.d")
        expected = {
            "20-root-verity.transfer": ("MatchPartitionType=usr-verity", "%M_@v.usr-verity.@u.raw.zst"),
            "25-root-verity-sig.transfer": ("MatchPartitionType=usr-verity-sig", "%M_@v.usr-verity-sig.@u.raw.zst"),
            "30-root.transfer": ("MatchPartitionType=usr", "%M_@v.usr.@u.raw.zst"),
            # A read-only boot file cannot be renamed, which is how attempts are counted.
            "90-uki.transfer": ("PathRelativeTo=boot", "Path=/EFI/Linux", "Mode=0644"),
        }
        self.assertFalse((sysupdate_dir / "10-uki.transfer").exists())
        for fname, needles in expected.items():
            body = (sysupdate_dir / fname).read_text(encoding="utf-8")
            for needle in needles:
                self.assertIn(needle, body, f"{fname} missing {needle}")

    def test_a_computer_without_a_network_has_no_failed_service(self):
        """The daily look fails then. The health check counts failed services, and a wrong signature stays one."""
        unit = Path(ROOT, "systemd/system/beonux-upgrade-check.service").read_text(encoding="utf-8")
        self.assertIn("\nSuccessExitStatus=1 5\n", unit)

    def test_the_update_command_can_try_once_and_go_back(self):
        """Verify beonux-update supports --about, --try-once, strict --keep, and --return-previous."""
        upd = Path(ROOT, "bin/beonux-update")
        script_body = upd.read_text(encoding="utf-8")
        self.assertNotIn("--no-reboot", script_body, "beonux-upgrade apply does not accept --no-reboot")

        for args, needle in (
            (["--help"], "--try-once"),
            (["--about"], "Personal files in /home remain intact"),
            (["--try-once", "--dry-run"], "bootctl set-oneshot"),
            (["--keep", "--dry-run"], "systemd-bless-boot good"),
            (["--return-previous", "--dry-run"], "beonux-upgrade rollback"),
        ):
            res = subprocess.run(["bash", str(upd), *args], capture_output=True, text=True, check=False)
            self.assertEqual(res.returncode, 0, f"{args}: {res.stderr}")
            self.assertIn(needle, res.stdout)

    def test_the_first_words_of_the_update_command_are_plain(self):
        """What a person sees first is one sentence, not the state of the start files."""
        upd = Path(ROOT, "bin/beonux-update")
        with tempfile.TemporaryDirectory() as td:
            release = Path(td, "os-release")
            release.write_text('NAME="Beonux"\nVERSION="0.0.2 (Prodigy)"\nVERSION_ID=0.0.2\n', encoding="utf-8")
            for file, said in ((release, "Beonux 0.0.2 (Prodigy)."), (Path(td, "none"), "Beonux.")):
                res = subprocess.run(["bash", str(upd)], input="4\n", capture_output=True, text=True, check=False,
                                     env={**os.environ, "BEONUX_OS_RELEASE": str(file)})
                self.assertEqual((res.returncode, res.stderr), (0, ""))
                self.assertIn(f"This computer runs {said}\n", res.stdout)
                self.assertNotRegex(res.stdout, "(?i)slot|bless|oneshot|uki")

    def test_keep_fails_without_the_tools_of_the_boot(self):
        """Never a success when nothing was kept."""
        upd = Path(ROOT, "bin/beonux-update")
        with tempfile.TemporaryDirectory() as td:
            empty_efi = Path(td) / "efi"
            empty_efi.mkdir()
            fail_env = {
                **os.environ,
                "BEONUX_NO_SUDO": "1",
                "BEONUX_BLESS_BIN": "/nonexistent-bless",
                "BEONUX_BOOTCTL_BIN": "/nonexistent-bootctl",
            }
            fail_res = subprocess.run(
                ["bash", str(upd), "--efi", str(empty_efi), "--keep"],
                capture_output=True, text=True, env=fail_env, check=False,
            )
            self.assertNotEqual(fail_res.returncode, 0)

    def test_keep_takes_the_system_that_runs_and_not_the_newest(self):
        """With stand-ins for bootctl and systemd-bless-boot."""
        upd = Path(ROOT, "bin/beonux-update")
        with tempfile.TemporaryDirectory() as td:
            empty_efi = Path(td) / "efi"
            linux_dir = empty_efi / "EFI/Linux"
            loader_dir = empty_efi / "loader"
            linux_dir.mkdir(parents=True)
            loader_dir.mkdir(parents=True)
            (linux_dir / "beonux_0.0.2.efi").write_bytes(b"booted")
            (linux_dir / "beonux_0.0.3.efi").write_bytes(b"newer-unbooted")
            state_file = Path(td) / "default.txt"
            state_file.write_text("beonux_0.0.1.efi\n", encoding="utf-8")

            mock_bless = Path(td) / "mock-bless"
            mock_bless.write_text("#!/usr/bin/env bash\nexit 0\n", encoding="utf-8")
            mock_bless.chmod(0o755)
            mock_bootctl = Path(td) / "mock-bootctl"
            mock_bootctl.write_text(
                f"""#!/usr/bin/env bash
set -euo pipefail
if [ "$1" = "list" ]; then
  def="$(cat "{state_file}")"
  printf '[{{"id":"beonux_0.0.2+2-0.efi","isSelected":true,"isDefault":false}},{{"id":"%s","isSelected":false,"isDefault":true}}]\\n' "$def"
elif [ "$1" = "set-default" ]; then
  printf '%s\\n' "$2" > "{state_file}"
  printf 'default %s\\n' "$2" > "{loader_dir}/loader.conf"
fi
""",
                encoding="utf-8",
            )
            mock_bootctl.chmod(0o755)
            ok_env = {
                **os.environ,
                "BEONUX_NO_SUDO": "1",
                "BEONUX_BLESS_BIN": str(mock_bless),
                "BEONUX_BOOTCTL_BIN": str(mock_bootctl),
            }
            ok_res = subprocess.run(
                ["bash", str(upd), "--efi", str(empty_efi), "--keep"],
                capture_output=True, text=True, env=ok_env, check=False,
            )
            self.assertEqual(ok_res.returncode, 0, ok_res.stderr)
            self.assertEqual(state_file.read_text(encoding="utf-8").strip(), "beonux_0.0.2.efi")
            self.assertIn("starts it from now on (beonux_0.0.2.efi)", ok_res.stdout)

    def test_the_package_names_the_application_and_library_licences(self):
        """Cargo names the program, and the package also ships the terms of its linked library."""
        root = Path(ROOT)
        manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(manifest["package"]["license"], "GPL-3.0-or-later")
        self.assertIn("license=('GPL-3.0-or-later' 'MIT OR Apache-2.0')", (root / "pkg/arch/PKGBUILD").read_text())
        for licence in ("GPL-3.0-or-later", "MIT", "Apache-2.0"):
            self.assertTrue((root / "LICENSES" / f"{licence}.txt").is_file())


if __name__ == "__main__":
    unittest.main()
