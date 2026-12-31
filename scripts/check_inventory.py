#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Hold docs/DEPENDENCIES.md to what this repository really takes from others.

Each crate that a Cargo.toml names, each action of a workflow, each program that
a workflow or a container installs with Cargo, and each container image needs a
line in a table there: its name in backquotes first, and the reason last. A line
about something that nothing uses any more is a fault too.

Standard library only, so any repository can run it with `python3 -I`.
"""

from __future__ import annotations

import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = "docs/DEPENDENCIES.md"
ACTION = re.compile(r"^\s*(?:- )?uses:\s*([\w.-]+/[\w.-]+)", re.M)
TOOL = re.compile(r"cargo install((?:(?: |\\\n)+(?:--?[a-z][\w-]*|https?://\S+|=?[\w.=-]+))+)")
IMAGE = re.compile(r"^FROM\s+([^\s@:]+)", re.M)
IN_WORKFLOW = re.compile(r"\b((?:debian|fedora|archlinux|ubuntu):[\w.-]+)@sha256:")
ROW = re.compile(r"^\| `([^`]+)` \|.*\| ([^|]+) \|$", re.M)
WITH_A_WORD = {"--version", "--git", "--rev", "--tag", "--root", "--vers"}


def crates_in(text: str) -> set[str]:
    """The crates of others that a Cargo.toml asks for: not those beside it."""
    cargo, found = tomllib.loads(text), set()
    places = [cargo, cargo.get("workspace", {}), *cargo.get("target", {}).values()]
    for place in places:
        for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
            for name, wish in place.get(kind, {}).items():
                known = wish if isinstance(wish, dict) else {}
                if "path" not in known and not known.get("workspace"):
                    found.add(known.get("package", name))
    return found


def tools_in(text: str) -> set[str]:
    """The programs that `cargo install` fetches."""
    found = set()
    for call in TOOL.findall(text):
        before = ""
        for word in call.replace("\\", " ").split():
            if re.fullmatch(r"[a-z][\w-]*", word) and before not in WITH_A_WORD:
                found.add(word)
            before = word
    return found


def used_by(files: dict[str, str]) -> set[str]:
    """Every name that these files take from others."""
    found = set()
    for name, text in files.items():
        if name.endswith("Cargo.toml"):
            found |= crates_in(text)
        elif name.startswith(".github/workflows/"):
            images = {image.split(":")[0] for image in IN_WORKFLOW.findall(text)}
            found |= set(ACTION.findall(text)) | tools_in(text) | images
        elif name.endswith("Dockerfile"):
            found |= set(IMAGE.findall(text)) | tools_in(text)
    return found


def faults_in(page: str, used: set[str]) -> list[str]:
    """What the page leaves out, and what it names for nothing."""
    told = dict(ROW.findall(page))
    faults = [f"{name} has no line in {PAGE}" for name in sorted(used - set(told))]
    faults += [f"{name} is in {PAGE}, and nothing uses it" for name in sorted(set(told) - used)]
    return faults + [f"{name} has no reason" for name, why in sorted(told.items()) if len(why.split()) < 3]


def main() -> int:
    """Compare the page with the files that Git knows."""
    listed = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    kept = [name for name in listed.splitlines() if name.endswith(("Cargo.toml", ".yml", "Dockerfile"))]
    used = used_by({name: (ROOT / name).read_text(encoding="utf-8") for name in kept if (ROOT / name).is_file()})
    faults = faults_in((ROOT / PAGE).read_text(encoding="utf-8"), used)
    print("\n".join(faults) if faults else f"dependencies: {len(used)} direct ones, each with its reason")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
