"""Exercise trial and default selection across the updater and bootctl boundary."""
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path


class BootTrialTest(unittest.TestCase):
    """Use isolated boot entries with the stable IDs returned by bootctl."""

    def test_a_trial_keeps_the_old_system_and_starts_the_new_one_once(self):
        """Ignore exhausted newer versions and fail on a contradictory firmware default."""
        wrapper = Path(__file__).resolve().parents[1] / "bin/beonux-update"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            linux = root / "EFI/Linux"
            linux.mkdir(parents=True)
            booted = "beonux-v3_0.0.1.efi"
            (linux / booted).touch()
            candidate = "beonux-v3_0.0.2.efi"
            entries = [
                {"id": booted, "path": str(linux / booted), "isSelected": True, "isDefault": True},
                {"id": candidate, "path": str(linux / "beonux-v3_0.0.2+3.efi"), "triesLeft": 3},
                {"id": "beonux-v3_0.0.3.efi", "path": str(linux / "beonux-v3_0.0.3+0-3.efi"), "triesLeft": 0},
            ]
            (root / "entries").write_text(json.dumps(entries))
            commands = {
                "bootctl": 'if [ "$1" = list ]; then cat "$FIXTURE/entries"; else echo "$*" >> "$FIXTURE/log"; fi',
                "upgrade": 'case "$1" in check) echo 0.0.2;; apply) echo "$*" >> "$FIXTURE/log";; esac',
                "bless": "exit 0",
            }
            for name, body in commands.items():
                path = root / name
                path.write_text("#!/bin/sh\n" + body + "\n")
                path.chmod(0o755)
            env = {**os.environ, "FIXTURE": tmp, "BEONUX_EFI_DIR": tmp, "BEONUX_NO_SUDO": "1",
                   "BEONUX_UPGRADE_BIN": str(root / "upgrade"), "BEONUX_BOOTCTL_BIN": str(root / "bootctl"),
                   "BEONUX_BLESS_BIN": str(root / "bless")}
            trial = subprocess.run(["bash", wrapper, "--try-once"], env=env, capture_output=True, text=True)
            self.assertEqual(trial.returncode, 0, trial.stderr)
            self.assertEqual((root / "log").read_text().splitlines(),
                             ["set-default " + booted, "apply --version 0.0.2", "set-oneshot " + candidate])
            self.refuse_the_second_signature(wrapper, env, root / "upgrade")
            entries[0]["isDefault"] = False
            entries[1]["isDefault"] = True
            (root / "entries").write_text(json.dumps(entries))
            (root / "loader").mkdir()
            (root / "loader/loader.conf").write_text("default " + booted + "\n")
            keep = subprocess.run(["bash", wrapper, "--keep"], env=env, capture_output=True, text=True)
            self.assertNotEqual(keep.returncode, 0)
            self.assertIn("this one is not kept (beonux-v3_0.0.1.efi)", keep.stderr)

    def refuse_the_second_signature(self, wrapper, env, upgrade):
        """The person reads why, in their language. Another failure keeps its own words."""
        works = upgrade.read_text()
        for status, language, words in ((3, "en_GB.UTF-8", "[ERROR] The second signature of this update is not right."),
                                        (3, "fr_FR.UTF-8", "[ERREUR] La seconde signature"),
                                        (4, "en_GB.UTF-8", "[ERROR] The signatures of this update could not be fetched."),
                                        (4, "fr_FR.UTF-8", "[ERREUR] Les signatures de cette mise à jour"), (1, "en_GB.UTF-8", None)):
            upgrade.write_text(works.replace('echo "$*" >> "$FIXTURE/log"', f"exit {status}"))
            trial = subprocess.run(["bash", wrapper, "--try-once"], env={**env, "LC_ALL": language}, capture_output=True, text=True)
            self.assertEqual(trial.returncode, status)
            self.assertIn(words or "", trial.stderr)
            self.assertEqual("signature" in trial.stderr, words is not None)
            self.assertNotIn("0.0.2", trial.stdout)
        upgrade.write_text(works)
