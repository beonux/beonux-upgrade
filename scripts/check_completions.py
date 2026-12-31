#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Compare what bash, fish and zsh offer on Tab with what the program itself says.

    scripts/check_completions.py PROGRAM

Reads the three files for the name of PROGRAM in completions/. Each has exactly
the options of `PROGRAM --help` and names each of its commands. A shell that is
installed here also reads its file; for another one the script says that nobody looked.
"""

import re
import shutil
import subprocess
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[1] / "completions"
OPTION = re.compile(r"(?<![\w-])--?[A-Za-z][\w-]*")
FISH = re.compile(r" -(l|s) ([\w-]+)")
READS = {"bash": "-n", "fish": "--no-execute", "zsh": "-n"}


def options_of(shell: str, text: str) -> set[str]:
    """The options that a file offers."""
    if shell == "fish":
        lines = [line.partition(" -d ")[0] for line in text.splitlines()]
        return {("--" if long == "l" else "-") + name for line in lines for long, name in FISH.findall(line)}
    if shell == "zsh":
        return set(re.findall(r"^ +'(--?[A-Za-z][\w-]*)\[", text, re.M))
    offered = re.findall(r"compgen -W ['\"](.*)['\"] --", text)
    return {name for words in offered for name in OPTION.findall(re.sub(r"\$\(.*?\)", "", words))}


def commands_of(said: str, name: str) -> set[str]:
    """The commands in the help: words at the start of a line, two spaces in, or behind the name of the program."""
    pattern = rf"^  (?:{re.escape(name)} )?([a-z][\w-]+)(?= |$)"
    return set(re.findall(pattern, said, re.M)) - {name}


def faults_in(shell: str, path: Path, said: str) -> list[str]:
    """What is wrong with the file for one shell."""
    text = path.read_text(encoding="utf-8")
    wanted, there = set(OPTION.findall(said)), options_of(shell, text)
    faults = [f"has no {name}" for name in sorted(wanted - there)]
    faults += [f"offers {name}, which the help does not have" for name in sorted(there - wanted)]
    commands = commands_of(said, path.stem.removeprefix("_"))
    faults += [f"has no command {name}" for name in sorted(commands) if not re.search(rf"\b{name}\b", text)]
    if shutil.which(shell):
        read = subprocess.run([shell, READS[shell], str(path)], capture_output=True, text=True)
        faults += [f"{shell} says: {read.stderr.strip()}"] if read.returncode or read.stderr else []
    else:
        print(f"{path.name}: not read by {shell}, which is not here")
    return [f"{path.name} {fault}" for fault in faults]


def main() -> int:
    """Check the files of the program that the command line names."""
    program = sys.argv[1]
    name = Path(program).name
    said = subprocess.run([program, "--help"], capture_output=True, text=True, timeout=30, check=True).stdout
    files = {"bash": f"{name}.bash", "fish": f"{name}.fish", "zsh": f"_{name}"}
    faults = [fault for shell, file in files.items() for fault in faults_in(shell, FOLDER / file, said)]
    print("\n".join(faults) if faults else f"completions of {name}: three shells offer what its help says")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
