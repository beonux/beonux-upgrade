"""What the update window says when it cannot go on, in both languages, and what it leaves alone."""
import json
import os
import re
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

WRAPPER = Path(__file__).resolve().parents[1] / "bin/beonux-update"
FRENCH = dict(re.findall(r"""^        '(.+)'\) printf '%s' "(.+)" ;;$""", WRAPPER.read_text(encoding="utf-8"), re.MULTILINE))
NOW, NEXT = "beonux_0.0.1.efi", "beonux_0.0.2.efi"
# Stand-ins for the programs of the system. Each writes down what it was asked to change.
PROGRAMS = {
    "bootctl": 'if [ "$1" = list ]; then cat "$ROOT/entries"; elif [ "$1" = "$BROKEN" ]; then echo "raw words" >&2; exit 1; else echo "bootctl $*" >> "$ROOT/log"; fi',
    "upgrade": 'case "$1" in check) [ "$OFFER" != offline ] || exit 1; [ "$OFFER" != unreleased ] || exit 5; [ "$OFFER" != forged ] || { echo "raw words" >&2; exit 3; }; echo "$OFFER";; "$BROKEN") echo "raw words" >&2; exit "$STATUS";; *) echo "upgrade $*" >> "$ROOT/log";; esac',
    # Like the real one, it refuses "good" when the version that runs is not on trial.
    "bless": 'case "$1 $TRIAL" in "status no") echo clean;; status*) echo indeterminate;; "good no") exit 1;; "$BROKEN"*) echo "raw words" >&2; exit 1;; *) echo "bless $*" >> "$ROOT/log";; esac',
    "logger": 'cat >> "$ROOT/journal"',
    "sudo": 'echo "sudo $1" >> "$ROOT/log"; exec "$@"',
    "id": "echo 1000",
    "mise": 'echo "mise $*" >> "$ROOT/log"',
    "beonux-search": 'echo "search $*" >> "$ROOT/log"',
}


class TestUpdateRefusals(unittest.TestCase):
    """A start partition in a folder, with the version that runs and the one that comes."""

    def setUp(self):
        """Everything is in order: the version runs, starts by default, and a new one is offered."""
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.root = Path(made.name)
        (self.root / "EFI/Linux").mkdir(parents=True)
        (self.root / "EFI/Linux" / NOW).touch()
        self.entries({"id": NOW, "path": NOW, "isSelected": True, "isDefault": True}, {"id": NEXT, "path": "beonux_0.0.2+3.efi", "triesLeft": 3})
        for name, body in PROGRAMS.items():
            path = self.root / name
            path.write_text(f"#!/bin/sh\n{body}\n", encoding="utf-8")
            path.chmod(0o755)

    def entries(self, *found):
        """What bootctl knows."""
        (self.root / "entries").write_text(json.dumps(found), encoding="utf-8")

    def surroundings(self, language="en_GB.UTF-8"):
        """Its files, its programs and its language."""
        return {**os.environ, "PATH": f"{self.root}:{os.environ['PATH']}", "ROOT": str(self.root), "OFFER": "0.0.2", "TRIAL": "yes", "BROKEN": "-", "STATUS": "1",
                "LC_ALL": language, "BEONUX_EFI_DIR": str(self.root), "BEONUX_NO_SUDO": "1", "BEONUX_BOOTCTL_BIN": "bootctl",
                "BEONUX_UPGRADE_BIN": "upgrade", "BEONUX_BLESS_BIN": "bless"}

    def window(self, *words, language="en_GB.UTF-8", typed="", **more):
        """Run the window. Its files, its programs and its language are ours."""
        return subprocess.run(["bash", WRAPPER, *words], env={**self.surroundings(language), **more}, input=typed, capture_output=True, text=True, check=False)

    def log(self):
        """What the stand-ins were asked to change."""
        path = self.root / "log"
        return path.read_text(encoding="utf-8").splitlines() if path.exists() else []

    def told(self, text, *words, code=1, **more):
        """The person reads this text in their language, and in French no sentence is left in English."""
        for language, wanted in (("en_GB.UTF-8", text), ("fr_FR.UTF-8", FRENCH[text])):
            done = self.window(*words, language=language, **more)
            self.assertEqual(done.returncode, code, done.stderr)
            for part in wanted.split("%s"):
                self.assertIn(part, done.stdout + done.stderr)
        for english in FRENCH:
            self.assertNotIn(max(english.split("%s"), key=len), done.stdout + done.stderr)

    def test_files_where_the_person_stands_are_never_run(self):
        """Python looks for its parts in the folder it is started in, and a downloaded one could hold anything."""
        with tempfile.TemporaryDirectory() as folder:
            for part in ("json", "pathlib"):
                (Path(folder) / f"{part}.py").write_text(f"open({str(self.root / 'ran')!r}, 'w').close()\n", encoding="utf-8")
            for words in ((), ("--try-once",), ("--keep",), ("--rollback",)):
                subprocess.run(["bash", WRAPPER, *words], env=self.surroundings(), cwd=folder, input="y\n", capture_output=True, text=True, check=False)
                self.assertFalse((self.root / "ran").exists(), words)

    def test_a_strange_version_is_no_update(self):
        """The version goes into the next commands, so it has exactly the form of a release."""
        for version in ("9.0.0-rc1", "9.0.0a", "0.0.2.0", "0.0.3_1", "0.0.2-dev.", "0.0.2 0.0.3"):
            with self.subTest(version=version):
                self.told("[ERROR] No update was found. Nothing was changed.", "--try-once", OFFER=version)
        self.assertEqual(self.log(), [])

    def test_a_missing_program_is_named_and_nothing_changes(self):
        """The updater, the start program, and the one that keeps a version."""
        text = "[ERROR] A part of this version is missing (%s). Nothing was changed. Choose the version before in the start menu."
        for words, name in (("--try-once", "BEONUX_UPGRADE_BIN"), ("--try-once", "BEONUX_BOOTCTL_BIN"), ("--keep", "BEONUX_BLESS_BIN"), ("--keep", "BEONUX_BOOTCTL_BIN")):
            with self.subTest(words=words, name=name):
                self.told(text, words, **{name: "not-there"})
        self.assertEqual(self.log(), [])

    def test_no_update_changes_nothing(self):
        """Also when the answer is no version at all."""
        for offer in ("", "none", "$(id)"):
            self.told("[ERROR] No update was found. Nothing was changed.", "--try-once", OFFER=offer)
        self.told("[ERROR] The search for an update did not work. Nothing was changed. Try again later.", "--try-once", OFFER="offline")
        self.told("[ERROR] The signature of this update is not right. The update was not installed.", "--try-once", code=3, OFFER="forged")
        self.told("There are no updates yet. Nothing was changed.", "--try-once", code=0, OFFER="unreleased")
        self.assertEqual(self.log(), [])

    def test_no_update_is_tried_without_a_way_back(self):
        """The running version is still on trial, or its start file is gone."""
        text = "[ERROR] The version you use now is not kept yet, so there would be no way back. Keep it first. Nothing was changed."
        self.told(text, "--try-once", BEONUX_BOOTED_ENTRY="beonux_0.0.1+2-1.efi")
        (self.root / "EFI/Linux" / NOW).unlink()
        self.told(text, "--try-once")
        self.assertEqual(self.log(), [])

    def test_an_unsure_way_back_stops_the_update(self):
        """Another version would start by itself, or nobody can say which one."""
        text = "[ERROR] The way back to this version could not be made sure. The update was not installed."
        self.entries({"id": NOW, "isSelected": True}, {"id": NEXT, "isDefault": True})
        self.told(text, "--try-once")
        self.entries()
        self.told(text, "--try-once", BEONUX_BOOTED_ENTRY=NOW)
        self.assertEqual({line.split()[0] for line in self.log()}, {"bootctl"})

    def test_an_update_that_left_no_start_entry_is_not_armed(self):
        """The new version is installed, but the next start stays with the old one."""
        self.entries({"id": NOW, "path": NOW, "isSelected": True, "isDefault": True})
        text = "[ERROR] The update is installed, but it cannot be tried at the next start. This version stays. Try again."
        self.told(text, "--try-once")
        self.assertIn("Expected exactly one bootable trial for beonux_0.0.2", self.journal())
        self.assertEqual([line for line in self.log() if "oneshot" in line], [])

    def journal(self):
        """What the programs said, once it is there. It is written beside the window."""
        path = self.root / "journal"
        for _ in range(100):
            if path.exists() and path.read_text(encoding="utf-8"):
                break
            time.sleep(0.02)
        return path.read_text(encoding="utf-8")

    def test_each_failure_ends_in_plain_words(self):
        """No network, no room, two at once, and programs that refuse. Their own words are for the journal."""
        arrived = "[ERROR] The update did not arrive whole, and was not installed. This version stays. Look whether the computer is online, and try again."
        busy = "[ERROR] Another update is at work. Nothing was changed here. Wait until it has ended."
        for words, broken, status, text in (
            ("--try-once", "apply", 1, arrived),
            ("--try-once", "apply", 3, "[ERROR] The second signature of this update is not right. The update was not installed."),
            ("--try-once", "apply", 4, "[ERROR] The signatures of this update could not be fetched. The update was not installed. Try again later."),
            ("--try-once", "apply", 6, "[ERROR] There is no room for the update. This version stays. Type sudo beonux-upgrade clean in a terminal, and try again."),
            ("--try-once", "apply", 7, busy),
            ("--try-once", "set-oneshot", 1, "[ERROR] The update is installed, but it cannot be tried at the next start. This version stays. Try again."),
            ("--keep", "good", 1, "[ERROR] This version could not be kept. Restart the computer, and try again."),
            ("--return-previous", "rollback", 1, "[ERROR] The version before could not be chosen. This version stays. Choose the other one in the start menu when the computer starts."),
            ("--return-previous", "rollback", 5, "[ERROR] There is no older version on this computer. Nothing was changed."),
            ("--return-previous", "rollback", 7, busy),
        ):
            with self.subTest(words=words, broken=broken, status=status):
                self.told(text, words, code=status, BROKEN=broken, STATUS=str(status))
                done = self.window(words, BROKEN=broken, STATUS=str(status))
                self.assertNotIn("raw words", done.stdout + done.stderr)
                self.assertIn("raw words", self.journal())
                (self.root / "journal").unlink()

    def test_a_start_menu_that_does_not_listen_changes_nothing_more(self):
        """The old version is the default already, or else the update stops."""
        self.entries({"id": NOW, "isSelected": True}, {"id": NEXT, "isDefault": True})
        self.told("[ERROR] The way back to this version could not be made sure. The update was not installed.", "--try-once", BROKEN="set-default")
        self.assertEqual(self.log(), [])

    def test_a_computer_that_does_not_know_its_version_says_so(self):
        """It ended without a word."""
        self.entries()
        self.told("[ERROR] The version you use now is not kept yet, so there would be no way back. Keep it first. Nothing was changed.", "--try-once")
        self.assertEqual(self.log(), [])

    def test_a_version_that_cannot_be_kept_says_why(self):
        """Nobody knows which one runs, its start file is gone, or another one would start."""
        self.told("[ERROR] The start file of this version is missing, so it cannot be kept.", "--keep", BEONUX_BOOTED_ENTRY=NEXT)
        self.told("[ERROR] Another version would still start, so this one is not kept (%s).", "--keep", BEONUX_BOOTED_ENTRY="beonux_0.0.1.efi",
                  BEONUX_BOOTCTL_BIN="true")
        (self.root / "log").unlink()
        for known in ("", "not json", "[]"):
            (self.root / "entries").write_text(known, encoding="utf-8")
            self.told("[ERROR] It is not known which version this computer started. Nothing was changed.", "--keep")
        self.assertEqual(self.log(), [])

    def test_a_kept_version_starts_from_now_on(self):
        """The counter of its trial goes from the name."""
        self.told("This version is kept. The computer starts it from now on (%s).", "--keep", code=0, BEONUX_BOOTED_ENTRY="beonux_0.0.1+2-1.efi")
        self.assertEqual(self.log()[:2], ["bless good", f"bootctl set-default {NOW}"])

    def test_an_older_version_that_was_started_by_hand_can_be_kept(self):
        """It passed its trial long ago, so there is nothing to approve. It only becomes the first one again."""
        self.told("This version is kept. The computer starts it from now on (%s).", "--keep", code=0, BEONUX_BOOTED_ENTRY=NOW, TRIAL="no")
        self.assertEqual(self.log(), [f"bootctl set-default {NOW}"] * 2)

    def test_a_good_update_and_the_way_back_speak_both_languages(self):
        """The two that end well."""
        self.told("Version %s is ready. Restart to try it.", "--try-once", code=0)
        self.told("Your files stay as they are. An app may not read files that its newer version has changed.", "--return-previous", code=0)
        self.assertEqual(self.log()[-1], "upgrade rollback")

    def test_a_change_asks_for_the_password_of_the_computer(self):
        """A person who is not root goes through sudo. What only reads does not."""
        self.window("--return-previous", BEONUX_NO_SUDO="")
        self.assertEqual(self.log(), ["sudo upgrade", "upgrade rollback"])
        self.window("--about", BEONUX_NO_SUDO="")
        self.assertEqual(self.log()[2:], ["upgrade status"])

    def test_the_tool_that_keeps_a_version_is_found_where_systemd_has_it(self):
        """It is not on the search path of a person. Nothing is changed without the start program."""
        done = self.window("--keep", BEONUX_BLESS_BIN="", BEONUX_BOOTCTL_BIN="not-there")
        self.assertEqual((done.returncode, self.log()), (1, []), done.stderr)

    def test_every_choice_of_the_window_does_what_it_says(self):
        """The first three start the window again with the same start partition."""
        for typed, words in (("1", "set-oneshot"), ("2", "set-default"), ("3", "upgrade rollback"), ("5", "mise upgrade --yes")):
            with self.subTest(typed=typed):
                self.assertEqual(self.window(typed=f"{typed}\n").returncode, 0)
                self.assertIn(words, "\n".join(self.log()))
        before = self.log()
        self.assertEqual(before[-1], "search --reindex")
        for typed in ("1\n", "2\n", "3\n", "5\n", "4\n", "\n", ""):
            self.assertEqual(self.window("--dry-run", "--efi", str(self.root), typed=typed).returncode, 0)
        self.assertEqual(self.log(), before)

    def test_the_window_stays_open_until_the_answer_was_read(self):
        """On a real terminal: it has the name of the app, says that it works, and closes at Return."""
        close, fermer = "Press Return to close this window.", "Appuyez sur Entrée pour fermer cette fenêtre."
        for typed, language, words, code in (
            ("1", "en_GB.UTF-8", ("\x1b]2;Software Update\a", "Getting the update.", "Version 0.0.2 is ready.", close), 0),
            ("2", "en_GB.UTF-8", ("This version is kept.", close), 0),
            ("3", "en_GB.UTF-8", ("The version before starts from now on. Restart to use it.", close), 0),
            ("9", "fr_FR.UTF-8", ("\x1b]2;Mise à jour logicielle\a", "Tapez un numéro de 1 à 5.", fermer), 1),
        ):
            with self.subTest(typed=typed):
                ours, theirs = os.openpty()
                self.addCleanup(os.close, ours)
                with subprocess.Popen(["bash", WRAPPER], env=self.surroundings(language), stdin=theirs, stdout=theirs, stderr=theirs) as window:
                    os.close(theirs)
                    shown = self.shown(ours, "close: " if code == 0 else "fermer : ")
                    os.write(ours, f"{typed}\n".encode())
                    shown += self.shown(ours, words[-1])
                    self.assertIsNone(window.poll())
                    os.write(ours, b"\n")
                    self.assertEqual(window.wait(10), code)
                for text in words:
                    self.assertIn(text, shown)

    def shown(self, screen, text):
        """What comes on the screen until this text is there."""
        shown = b""
        while text.encode() not in shown:
            shown += os.read(screen, 4096)
        return shown.decode()

    def test_a_key_from_before_the_question_is_no_answer(self):
        """A 3 before the menu is there goes nowhere, and Return during an update does not close the window."""
        slow = self.root / "upgrade"
        slow.write_text(slow.read_text(encoding="utf-8").replace('*) echo', '*) touch "$ROOT/works"; sleep 1; echo'), encoding="utf-8")
        ours, theirs = os.openpty()
        self.addCleanup(os.close, ours)
        os.write(ours, b"3\n")
        with subprocess.Popen(["bash", WRAPPER], env=self.surroundings(), stdin=theirs, stdout=theirs, stderr=theirs) as window:
            os.close(theirs)
            self.shown(ours, "close: ")
            os.write(ours, b"1\n")
            while not (self.root / "works").exists():
                time.sleep(0.01)
            os.write(ours, b"\n\nno")
            self.shown(ours, "Press Return to close this window.")
            with self.assertRaises(subprocess.TimeoutExpired):
                window.wait(0.5)
            os.write(ours, b"\n")
            self.assertEqual(window.wait(10), 0)
        self.assertNotIn("upgrade rollback", self.log())

    def test_an_unknown_word_shows_the_help(self):
        """And the help alone is no error."""
        wrong, asked = self.window("--keeep"), self.window("--help")
        self.assertEqual((wrong.returncode, asked.returncode), (1, 0))
        self.assertIn("Unknown option: --keeep", wrong.stderr)
        self.assertIn(asked.stdout, wrong.stderr)


if __name__ == "__main__":
    unittest.main()
