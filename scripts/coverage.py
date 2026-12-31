#!/usr/bin/env python3
"""Fail unless the tests run every line of every Python and shell program in this repository.

Use: coverage.py [lowest percentage, 100 if not given] [folder]. A repository
that is not there yet names its own number in the Makefile, and only raises it.

Standard library only. The programs that a test starts are measured too. A line
counts when Python gives it code. In a shell program it counts when a command
begins on it: bash says which lines it runs. Not measured: tests, fuzz targets,
PKGBUILD, a program for another shell, and the two that start the tests themselves.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
import types
from collections.abc import Iterator
from pathlib import Path

ARGS = [*sys.argv[1:], *["100", str(Path(__file__).parents[1])][len(sys.argv) - 1 :]]
FLOOR, ROOT = float(ARGS[0]), Path(ARGS[1]).resolve()
NOT_MEASURED = ("tests/", "fuzz/", ".clusterfuzzlite/", "scripts/bench.sh", "scripts/coverage.sh")
# Python runs a file of this name whenever it starts, so programs started by a test are seen as well.
RECORDER = '''
import atexit, os, sys
_root, _out, _seen = os.environ["COVERAGE_ROOT"], os.environ["COVERAGE_OUT"], set()
_use = sys.monitoring
def _line(code, line):
    name = os.path.realpath(code.co_filename)
    if name.startswith(_root):
        _seen.add((name, line))
    return _use.DISABLE
def _save():
    with open(os.path.join(_out, f"{os.getpid()}-{id(_seen)}"), "w", encoding="utf-8") as file:
        file.writelines(f"{line} {name}\\n" for name, line in _seen)
_use.use_tool_id(_use.COVERAGE_ID, "beonux")
_use.register_callback(_use.COVERAGE_ID, _use.events.LINE, _line)
_use.set_events(_use.COVERAGE_ID, _use.events.LINE)
atexit.register(_save)
'''
# Bash reads this file when it starts a program, and then writes each line that it runs to a file of its own.
TRACER = '''if [ "${BASH_VERSINFO[0]}" -ge 5 ]; then
    exec {BASH_XTRACEFD}>>"$COVERAGE_OUT/$$.shell"
    PS4='+|${BASH_SOURCE-}|${LINENO}|'
    set -x
fi
'''
TRACED = re.compile(r"^\++\|([^|]+)\|(\d+)\|", re.MULTILINE)
HERE = re.compile(r"(?<!<)<<-?\s*(['\"]?)(\w+)\1")
# A quotation mark, or a round bracket that begins a command or a list inside a line.
OPENS = re.compile(r".?['\"]|[$=<>(]\(", re.DOTALL)
# Words that only hold others together, the head of a function, and the pattern of a case: bash runs nothing there.
FRAME = re.compile(r"(?:(?:then|else|do|done|fi|esac|;;|[{})])\s*)+|done\s*<.*|\w+\(\)\s*\{|[^()]+\)(?:\s*;;)?")


def lines_of(code: types.CodeType) -> set[int]:
    """Lines with code, in this block and the blocks inside it."""
    found = {line for _, _, line in code.co_lines() if line}
    for inner in code.co_consts:
        # Python 3.14 keeps annotations in a block that runs only when a program asks for them.
        if isinstance(inner, types.CodeType) and inner.co_name != "__annotate__":
            found |= lines_of(inner)
    return found


def opened(sign: str, before: str, still_open: str) -> str:
    """What is open after a sign. It ends the quotation mark or bracket inside of all, or begins one, or does nothing."""
    inner = still_open[-1:]
    if (sign == inner and sign in "'\"") or (sign == ")" and inner == "("):
        return still_open[:-1]
    begins = inner != "'" and OPENS.fullmatch(before + sign) and (inner != '"' or sign == "(")
    return still_open + sign if begins else still_open


def bare(line: str, still_open: str) -> tuple[str, str]:
    """A line of shell without its comment, and what is open after it: quotation marks and `$(`, the last one inside."""
    skip = False
    for at, sign in enumerate(line):
        if skip:
            skip = False
            continue
        before = line[at - 1 : at]
        if sign == "#" and still_open[-1:] in ("", "(") and not before.strip():
            return line[:at].strip(), still_open
        skip = sign == "\\" and still_open[-1:] != "'"
        still_open = opened(sign, before, still_open)
    return line.strip(), still_open


def code_of(text: str) -> Iterator[tuple[int, str, str]]:
    """Each line of a shell program with its number and what is open after it. Texts for a command are left out."""
    still_open = end = ""
    for number, line in enumerate(text.splitlines(), 1):
        if end:
            end = "" if line.strip() == end else end
            continue
        code, still_open = bare(line, still_open)
        here = HERE.search(code)
        end = here[2] if here else ""
        yield number, code, still_open


def commands_of(text: str) -> dict[int, int]:
    """Each line of a shell program that belongs to a command, with the line on which that command begins."""
    found: dict[int, int] = {}
    start = 0
    for number, code, still_open in code_of(text):
        if start or (code and not FRAME.fullmatch(code)):
            start = start or number
            found[number] = start
        if not still_open and not code.endswith(("\\", "|", "&&")):
            start = 0
    return found


def programs(suffix: str, first: bytes) -> list[Path]:
    """Every program of one language in Git, by its name or its first line."""
    listed = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT, text=True)
    found = []
    for name in filter(None, listed.split("\0")):
        path = ROOT / name
        if name.startswith(NOT_MEASURED) or path.is_symlink() or not path.is_file():
            continue
        if path.suffix == suffix or (not path.suffix and first in path.open("rb").readline()):
            found.append(path)
    return found


def run_tests(out: str) -> int:
    """Run the tests with the recorder on, and return their exit status."""
    Path(out, "sitecustomize.py").write_text(RECORDER, encoding="utf-8")
    Path(out, "tracer").write_text(TRACER, encoding="utf-8")
    env = dict(os.environ, COVERAGE_ROOT=f"{ROOT}/", COVERAGE_OUT=out, PYTHONPATH=out, BASH_ENV=f"{out}/tracer")
    return subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", "tests"], cwd=ROOT, env=env).returncode


def reached(out: str) -> dict[Path, set[int]]:
    """The lines that ran, for each file."""
    seen: dict[Path, set[int]] = {}
    for record in Path(out).glob("*-*"):
        for entry in record.read_text(encoding="utf-8").splitlines():
            line, name = entry.split(" ", 1)
            seen.setdefault(Path(name), set()).add(int(line))
    for record in Path(out).glob("*.shell"):
        for name, line in TRACED.findall(record.read_text(encoding="utf-8", errors="replace")):
            seen.setdefault((ROOT / name).resolve(), set()).add(int(line))
    return seen


def measured(seen: dict[Path, set[int]]) -> list[tuple[Path, set[int], set[int]]]:
    """For each program its lines, and those of them that ran."""
    found = []
    for path in programs(".py", b"python3"):
        lines = lines_of(compile(path.read_text(encoding="utf-8"), str(path), "exec"))
        found.append((path, lines, lines & seen.get(path, set())))
    for path in programs(".sh", b"bash"):
        begins = commands_of(path.read_text(encoding="utf-8"))
        found.append((path, set(begins.values()), {begins[line] for line in seen.get(path, set()) & begins.keys()}))
    return found


def main() -> int:
    """Run the tests and compare the lines they reach with the lines there are."""
    with tempfile.TemporaryDirectory() as out:
        status = run_tests(out)
        seen = reached(out)
    total = missed = 0
    for path, lines, ran in measured(seen):
        left = sorted(lines - ran)
        total, missed = total + len(lines), missed + len(left)
        if left:
            print(f"[coverage] {path.relative_to(ROOT)}: {len(left)} of {len(lines)} lines never run: {left}")
    share = 100 * (total - missed) / max(total, 1)
    print(f"[coverage] {share:.2f}% of {total} lines, at least {FLOOR:g}% needed")
    return 1 if status or share < FLOOR else 0


if __name__ == "__main__":
    sys.exit(main())
