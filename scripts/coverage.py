#!/usr/bin/env python3
"""Fail unless the tests run every line of every Python program in this repository.

Use: coverage.py [lowest percentage, 100 if not given] [folder]. A repository
that is not there yet names its own number in the Makefile, and only raises it.

Standard library only. The programs that a test starts are measured too. A line
counts when Python gives it code. Tests and fuzz targets are not measured.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import types
from pathlib import Path

ARGS = [*sys.argv[1:], *["100", str(Path(__file__).parents[1])][len(sys.argv) - 1 :]]
FLOOR, ROOT = float(ARGS[0]), Path(ARGS[1]).resolve()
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


def lines_of(code: types.CodeType) -> set[int]:
    """Lines with code, in this block and the blocks inside it."""
    found = {line for _, _, line in code.co_lines() if line}
    for inner in code.co_consts:
        # Python 3.14 keeps annotations in a block that runs only when a program asks for them.
        if isinstance(inner, types.CodeType) and inner.co_name != "__annotate__":
            found |= lines_of(inner)
    return found


def programs() -> list[Path]:
    """Every Python program in Git, by its name or its first line."""
    listed = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT, text=True)
    found = []
    for name in filter(None, listed.split("\0")):
        path = ROOT / name
        if name.startswith(("tests/", "fuzz/")) or path.is_symlink() or not path.is_file():
            continue
        if path.suffix == ".py" or (not path.suffix and b"python3" in path.open("rb").readline()):
            found.append(path)
    return found


def run_tests(out: str) -> int:
    """Run the tests with the recorder on, and return their exit status."""
    Path(out, "sitecustomize.py").write_text(RECORDER, encoding="utf-8")
    env = dict(os.environ, COVERAGE_ROOT=f"{ROOT}/", COVERAGE_OUT=out, PYTHONPATH=out)
    return subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", "tests"], cwd=ROOT, env=env).returncode


def reached(out: str) -> dict[Path, set[int]]:
    """The lines that ran, for each file."""
    seen: dict[Path, set[int]] = {}
    for record in Path(out).glob("*-*"):
        for entry in record.read_text(encoding="utf-8").splitlines():
            line, name = entry.split(" ", 1)
            seen.setdefault(Path(name), set()).add(int(line))
    return seen


def main() -> int:
    """Run the tests and compare the lines they reach with the lines there are."""
    with tempfile.TemporaryDirectory() as out:
        status = run_tests(out)
        seen = reached(out)
    total = missed = 0
    for path in programs():
        lines = lines_of(compile(path.read_text(encoding="utf-8"), str(path), "exec"))
        left = sorted(lines - seen.get(path, set()))
        total, missed = total + len(lines), missed + len(left)
        if left:
            print(f"[coverage] {path.relative_to(ROOT)}: {len(left)} of {len(lines)} lines never run: {left}")
    share = 100 * (total - missed) / max(total, 1)
    print(f"[coverage] {share:.2f}% of {total} lines, at least {FLOOR:g}% needed")
    return 1 if status or share < FLOOR else 0


if __name__ == "__main__":
    sys.exit(main())
