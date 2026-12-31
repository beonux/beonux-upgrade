#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""How hard each function is to read, measured with rust-code-analysis.

The limits come from the repository standard:

    cyclomatic (McCabe)      <= 10 per function
    cognitive (SonarSource)  <= 15 per function
    Halstead difficulty      <= 30 per function
    lines of code            <= 60 per function, <= 500 per file

Every Rust and Python file that git knows is measured, so a new folder
cannot be forgotten. `complexity-baseline.txt` lists what was over a limit
before, one per line as `path::function metric=value`, or `path lines=value`
for a whole file. None may get worse, and any other one fails the run.

Usage:
    scripts/complexity_check.py            # compare with the baseline
    scripts/complexity_check.py --update   # write a baseline that is no longer
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).absolute().parent.parent
BASELINE = ROOT / "complexity-baseline.txt"
CEILINGS = {"cyclomatic": 10, "cognitive": 15, "halstead": 30, "sloc": 60}
FILE_LINES = 500
# Values are written with six digits.
ROUNDED = 0.001

Over = dict[str, dict[str, float]]


def said_by(*call: str) -> str:
    """What this program writes. It ends the run when it fails or is not there."""
    try:
        return subprocess.run(call, capture_output=True, text=True, check=True, cwd=ROOT).stdout  # noqa: S603
    except FileNotFoundError:
        sys.exit(f"{call[0]} not found. For the tool: cargo install --locked rust-code-analysis-cli")


def sources() -> list[str]:
    """Every Rust and Python file that git knows and that is still there."""
    names = said_by("git", "ls-files", "-z", "*.rs", "*.py").split("\0")
    return [name for name in names if name and (ROOT / name).is_file()]


def over_in(space: dict, path: str) -> Over:
    """The functions in this part of a file that are over a limit, with what is."""
    found: Over = {}
    for part in space.get("spaces", []):
        if part["kind"] == "function":
            metrics = part["metrics"]
            values = {
                "cyclomatic": metrics["cyclomatic"]["sum"],
                "cognitive": metrics["cognitive"]["sum"],
                "halstead": metrics["halstead"].get("difficulty") or 0.0,
                "sloc": metrics["loc"]["sloc"],
            }
            over = {name: value for name, value in values.items() if value > CEILINGS[name]}
            found |= {f"{path}::{part['name']}": over} if over else {}
        found |= over_in(part, path)
    return found


def measure(files: list[str]) -> Over:
    """Every function that is over a limit. A file that was not measured ends the run."""
    chosen = [word for name in files for word in ("-p", name)]
    lines = said_by("rust-code-analysis-cli", "-m", "-O", "json", *chosen).splitlines()
    pages = [json.loads(line) for line in lines if line.strip()]
    missing = set(files) - {page["name"] for page in pages}
    # A file without a line of code has no numbers.
    missing = {name for name in missing if (ROOT / name).read_text(encoding="utf-8").strip()}
    if missing:
        sys.exit(f"not measured: {', '.join(sorted(missing))}")
    found: Over = {}
    for page in pages:
        found |= over_in(page, page["name"])
    return found


def known_lines() -> list[str]:
    """The baseline, line by line."""
    return BASELINE.read_text(encoding="utf-8").splitlines() if BASELINE.exists() else []


def known() -> Over:
    """The functions that were over a limit before."""
    base: Over = {}
    for line in known_lines():
        if line.strip() and not line.startswith("#"):
            key, *metrics = line.split()
            base[key] = {name: float(value) for name, value in (metric.split("=") for metric in metrics)}
    return base


def write(found: Over) -> None:
    """Write the baseline again, below the words that it begins with."""
    lines = [line for line in known_lines() if line.startswith("#")]
    for key, over in sorted(found.items()):
        lines.append(f"{key} {' '.join(f'{name}={value:g}' for name, value in sorted(over.items()))}")
    BASELINE.write_text("\n".join(lines) + "\n", encoding="utf-8")


def worse(found: Over, base: Over) -> list[str]:
    """Each value that is over its limit and over what was known."""
    return [
        f"{key}: {name}={value:g} (limit {CEILINGS.get(name, FILE_LINES)})"
        for key, over in sorted(found.items())
        for name, value in over.items()
        if value > base.get(key, {}).get(name, 0) + ROUNDED
    ]


def long_files(files: list[str]) -> Over:
    """Each file with too many lines."""
    counts = {name: len((ROOT / name).read_text(encoding="utf-8").splitlines()) for name in files}
    return {name: {"lines": lines} for name, lines in counts.items() if lines > FILE_LINES}


def main() -> int:
    """Measure, compare, and say what is over."""
    files = sources()
    found, base = measure(files) | long_files(files), known()
    if "--update" in sys.argv[1:]:
        if base and len(found) > len(base):
            sys.exit("the baseline may not grow")
        write(found)
        print(f"baseline: {len(found)} over a limit")
        return 0
    faults = worse(found, base)
    print("\n".join(faults) or f"complexity: {len(files)} files measured, {len(found)} known over a limit")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
