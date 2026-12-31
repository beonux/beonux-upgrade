# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Every crate root forbids unsafe code and asks for documentation.

The files named as arguments may hold unsafe code: calls to the system or to
the graphics card that no safe function offers. Their crates deny it instead,
each place says why it is right, and no other file has any.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

DOCS = "#![warn(missing_docs)]"
FORBID, DENY = "#![forbid(unsafe_code)]", "#![deny(unsafe_code)]"
# Comments, texts and characters: the word in them is no code.
APART = re.compile(r'//[^\n]*|/\*.*?\*/|r(#+)".*?"\1|"(?:\\.|[^"\\])*"', re.DOTALL)
CODE = re.compile(r"\bunsafe\b|\b(?:allow|expect)\(\s*unsafe_code")
REASON = re.compile(r"SAFETY:|Safety")


def packages(folder: Path) -> list[dict]:
    """The packages that this folder's Cargo.toml and its fuzz targets name."""
    found = []
    for manifest in (folder / "Cargo.toml", folder / "fuzz/Cargo.toml"):
        if manifest.exists():
            words = ["cargo", "metadata", "--no-deps", "--format-version=1"]
            told = subprocess.run(
                [*words, "--manifest-path", str(manifest)],
                check=True,
                stdout=subprocess.PIPE,
            )
            found += json.loads(told.stdout)["packages"]
    return found


def root_faults(package: dict, folder: Path, named: set[Path]) -> list[str]:
    """What is missing at the top of each crate of one package."""
    home = Path(package["manifest_path"]).parent
    mine = any(home in file.parents for file in named)
    faults = []
    for path in {Path(target["src_path"]) for target in package["targets"]}:
        lines = path.read_text(encoding="utf-8").splitlines()
        if DOCS not in lines:
            faults.append(f"{path.relative_to(folder)}: no {DOCS}")
        if FORBID not in lines and not (mine and DENY in lines):
            faults.append(f"{path.relative_to(folder)}: no {FORBID}")
    return faults


def file_faults(path: Path, folder: Path, named: set[Path]) -> list[str]:
    """Unsafe code where none may be, or a place without its reason."""
    text = path.read_text(encoding="utf-8")
    holds = CODE.search(APART.sub("", text)) is not None
    short = path.relative_to(folder)
    if path not in named:
        return [f"{short}: unsafe code"] if holds else []
    if not holds:
        return [f"{short}: is named, and holds no unsafe code any more"]
    return [] if REASON.search(text) else [f"{short}: does not say why it is right"]


def rust_files(folder: Path) -> list[Path]:
    """Every Rust file that git knows and that is still there."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "*.rs"], check=True, stdout=subprocess.PIPE
    )
    files = [folder / name for name in listed.stdout.decode().split("\0") if name]
    return [path for path in files if path.exists()]


def main(names: list[str]) -> int:
    """Say each fault, and fail when there is one."""
    folder = Path.cwd().resolve()
    named = {folder / name for name in names}
    faults = [f"{file}: is named, and is not there" for file in named if not file.exists()]
    for package in packages(folder):
        faults += root_faults(package, folder, named)
    for path in rust_files(folder):
        faults += file_faults(path, folder, named)
    print(
        "\n".join(sorted(faults)) or f"unsafe code: {len(named)} named files, no other"
    )
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
