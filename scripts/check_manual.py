#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Compare a manual page with what the program itself says.

    scripts/check_manual.py man/NAME.1 PROGRAM [--help-all]

Every option that `PROGRAM --help` names must be in the page, and every option
of the page in the help, but for the one that asks for it. A command, a word that follows the name of the
program in the help, must be in the page as well. groff must lay the page out
without a word of complaint; without groff the script says that nobody looked.
"""

from __future__ import annotations

import re
import shutil
import subprocess
import sys
from pathlib import Path

OPTION = re.compile(r"(?<![\w-])--?[A-Za-z][\w-]*")


def help_of(program: str, ask: str) -> str:
    """What the program says when it is asked for help, without a screen."""
    answer = subprocess.run([program, ask], capture_output=True, text=True, timeout=30)
    if answer.returncode:
        raise SystemExit(f"{program} {ask} ends with {answer.returncode}: {answer.stderr}")
    return answer.stdout


def complaints_about(page: Path) -> list[str]:
    """What groff says while it lays the page out."""
    if not shutil.which("groff"):
        print(f"{page}: the layout was not checked, as there is no groff here")
        return []
    call = ["groff", "-man", "-Tutf8", "-ww", "-z", str(page)]
    return subprocess.run(call, capture_output=True, text=True).stderr.splitlines()


def commands_in(text: str, name: str) -> set[str]:
    """The words that stand directly behind the name of the program."""
    return set(re.findall(rf"^\s*(?:Usage: )?{re.escape(name)} ([a-z]+)\b", text, re.M))


def shown_in(page: Path) -> str:
    """The words of a page as a person reads them: without its fonts, its notes and its written dashes."""
    shown = re.sub(r"\\f[A-Z]|\\&", "", page.read_text(encoding="utf-8")).replace("\\-", "-")
    return "\n".join(line for line in shown.splitlines() if not line.startswith('.\\"'))


def main() -> int:
    """Compare the page with the help of its program, and say what differs."""
    page, program = Path(sys.argv[1]), sys.argv[2]
    ask = sys.argv[3] if len(sys.argv) > 3 else "--help"
    faults = [f"layout: {line}" for line in complaints_about(page)]
    shown, said = shown_in(page), help_of(program, ask)
    wanted, written = set(OPTION.findall(said)), set(OPTION.findall(shown))
    faults += [f"the help has {name}, the page does not" for name in sorted(wanted - written)]
    faults += [f"the page has {name}, the help does not" for name in sorted(written - wanted - {ask})]
    commands = commands_in(said, page.stem)
    faults += [f"the page does not name the command {name}" for name in sorted(commands) if name not in shown]
    for fault in faults:
        print(f"{page}: {fault}")
    if not faults:
        print(f"{page}: {len(wanted)} options and {len(commands)} commands, as in the help")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
