# SPDX-License-Identifier: MIT
"""Every page writes the name as the brand does: Beonux.

Code, addresses, names of packages and quoted words stay as they are.
"""

import re
import subprocess
import sys
from pathlib import Path

NAME = re.compile(r"(?<![-./_@:\w])beonux\b(?![-./_:@=]\w|[-/_@=])|\bbeon[iy]x\b", re.IGNORECASE)
NOT_PROSE = re.compile(
    r"^ *(```|~~~).*?^ *\1|<!--.*?-->|`[^`\n]*`|\]\([^)\n]*\)|<[^>\n]*>|https?://\S+|\"[^\"\n]*\"|“[^”\n]*”",
    re.MULTILINE | re.DOTALL,
)


def wrong(text):
    """Each other spelling, by its place in the text."""
    prose = NOT_PROSE.sub(lambda part: re.sub(r"[^\n]", " ", part[0]), text)
    return [word for word in NAME.finditer(prose) if word[0] not in ("Beonux", "BEONUX")]


def main():
    """Name each page, line and spelling."""
    told = [word[0] for word in wrong('Beonux, beonux. BeOnux `beonux` beonux-ai "beonux" Beonix')]
    found = [] if told == ["beonux", "BeOnux", "Beonix"] else ["This check does not tell the spellings apart."]
    for page in subprocess.run(["git", "ls-files", "*.md"], capture_output=True, text=True, check=True).stdout.splitlines():
        # The rules for agents and notes of releases change only by the owner's hand.
        if page.startswith(".github/releases/") or Path(page).name in ("AGENTS.md", "CLAUDE.md") or not Path(page).exists():
            continue
        text = Path(page).read_text(encoding="utf-8")
        found += [f"{page}:{text.count(chr(10), 0, word.start()) + 1}: {word[0]}" for word in wrong(text)]
    sys.exit("\n".join(["Write the name Beonux:", *found]) if found else 0)


if __name__ == "__main__":
    main()
