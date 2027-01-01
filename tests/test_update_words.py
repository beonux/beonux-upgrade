"""The update window speaks the language of the person."""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

WRAPPER = Path(__file__).resolve().parents[1] / "bin/beonux-update"


def window(language, *words, typed="", failed=""):
    """Everything the window shows, with a made-up version and a note about a failed one."""
    with tempfile.NamedTemporaryFile("w", suffix="-release") as release:
        release.write('VERSION="0.0.1"\n')
        release.flush()
        note = Path(release.name + "-failed")
        note.write_text(failed, encoding="utf-8")
        env = {**os.environ, "LC_ALL": language, "BEONUX_OS_RELEASE": release.name, "BEONUX_NO_SUDO": "1",
               "BEONUX_FAILED_VERSION": str(note)}
        found = subprocess.run(["bash", WRAPPER, *words], env=env, input=typed, capture_output=True, text=True, check=False)
        note.unlink()
    return found.stdout + found.stderr


class TestUpdateWords(unittest.TestCase):
    """French for a person who reads French, English for everybody else."""

    def test_the_window_is_in_the_language_of_the_person(self):
        """The title, the version, the choices and the answer to a wrong one."""
        french, english = window("fr_FR.UTF-8", typed="9\n"), window("de_DE.UTF-8", typed="9\n")
        for line in ("=== Mise à jour ===", "Cet ordinateur utilise Beonux 0.0.1.", "4. Fermer", "Tapez un numéro de 1 à 5."):
            self.assertIn(line, french)
        for line in ("=== Software Update ===", "This computer runs Beonux 0.0.1.", "4. Close", "Type a number from 1 to 5."):
            self.assertIn(line, english)
            self.assertNotIn(line, french)

    def test_the_version_is_the_one_of_the_package(self):
        """The long and the short option print one line."""
        for option in ("--version", "-V"):
            self.assertEqual(window("C", option), "beonux-update 0.0.1\n")

    def test_a_person_reads_which_version_did_not_start_well(self):
        """A damaged or empty note says nothing."""
        for language, words in (("en_GB.UTF-8", "Version 0.0.2 did not start well"), ("fr_FR.UTF-8", "La version 0.0.2 n’a pas")):
            self.assertIn(words, window(language, failed="0.0.2\nfailed services: a.service\n"))
        for damaged in ("", "\n0.0.2\n", "$(id)\n"):
            self.assertNotIn("did not start well", window("en_GB.UTF-8", failed=damaged), damaged)

    def test_every_text_has_a_french_one(self):
        """Also those that a test cannot bring about. A place for a name stays in both."""
        text = WRAPPER.read_text(encoding="utf-8")
        table = dict(re.findall(r'''^        '(.+)'\) printf '%s' "(.+)" ;;$''', text, re.MULTILINE))
        said = set(re.findall(r"\b(?:say|refuse) '([^']+)'", text))
        self.assertGreater(len(said), 20)
        self.assertEqual(said, set(table))
        for english, french in table.items():
            self.assertEqual(english.count("%s"), french.count("%s"), english)
        spoken = text[text.index("\ncase \"$MODE\" in"):]
        self.assertEqual(re.findall(r'echo "(?!\[dry-run\]).+', spoken), [])


if __name__ == "__main__":
    unittest.main()
