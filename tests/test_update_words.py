"""The update window speaks the language of the person."""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

WRAPPER = Path(__file__).resolve().parents[1] / "bin/beonux-update"


def window(language, *words, typed=""):
    """Everything the window shows, with a made-up version."""
    with tempfile.NamedTemporaryFile("w", suffix="-release") as release:
        release.write('VERSION="0.0.1"\n')
        release.flush()
        env = {**os.environ, "LC_ALL": language, "BEONUX_OS_RELEASE": release.name, "BEONUX_NO_SUDO": "1"}
        found = subprocess.run(["bash", WRAPPER, *words], env=env, input=typed, capture_output=True, text=True, check=False)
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

    def test_every_text_has_a_french_one(self):
        """Also those that a test cannot bring about. A place for a name stays in both."""
        text = WRAPPER.read_text(encoding="utf-8")
        table = dict(re.findall(r'''^        '(.+)'\) printf '%s' "(.+)" ;;$''', text, re.MULTILINE))
        said = set(re.findall(r"\bsay '([^']+)'", text))
        self.assertGreater(len(said), 20)
        self.assertEqual(said, set(table))
        for english, french in table.items():
            self.assertEqual(english.count("%s"), french.count("%s"), english)
        spoken = text[text.index("\ncase \"$MODE\" in"):]
        self.assertEqual(re.findall(r'echo "(?!\[dry-run\]).+', spoken), [])


if __name__ == "__main__":
    unittest.main()
