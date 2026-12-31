#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check the links in the Markdown files of a repository.

Each link to a file of our own must lead to a file that Git knows, and each
link to a heading to a heading. `file.rs#L12` needs a line 12. Text inside
code is left alone.

    scripts/check_links.py                    our own files, without a network
    scripts/check_links.py --network          asks for each outside link as well
    scripts/check_links.py --except pages     leaves out a folder or a file

A folder with a page generator of its own, whose links are addresses of the
finished site, belongs behind `--except`. An outside address that answers with
"too many requests" or "forbidden" counts as unknown, not as broken.

Standard library only, so any repository can run it with `python3 -I`.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from functools import cache
from pathlib import Path
from urllib.parse import unquote

FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
INLINE = re.compile(r"!?\[(?:[^\[\]]|\[[^\]]*\])*\]\(\s*(<[^>]*>|[^\s)]+)(?:\s+[\"'(][^)]*)?\)")
PICTURE = re.compile(r"!\[[^\]]*\]\(\s*([^\s)]+)")
REFERENCE = re.compile(r"^ {0,3}\[(?!\^)[^\]]+\]:\s*(\S+)")
ATTRIBUTE = re.compile(r"<(?:a|img|source)\b[^>]*?\b(?:href|src|srcset)=[\"']([^\"']+)[\"']")
AUTOLINK = re.compile(r"<(https?://[^>\s]+)>")
ANCHOR = re.compile(r"<[a-z0-9]+\b[^>]*?\b(?:id|name)=[\"']([^\"']+)[\"']", re.IGNORECASE)
HEADING = re.compile(r"^ {0,3}#{1,6}\s+(.*?)\s*#*\s*$")
ASKING = {"User-Agent": "check_links/1", "Accept": "text/html,*/*"}
UNKNOWN = {401, 403, 405, 406, 429, 999}


def read_prose(path: Path) -> list[str]:
    """The lines of a page, with everything inside a code block empty."""
    lines, fence = [], ""
    for line in path.read_text(encoding="utf-8").splitlines():
        mark = FENCE.match(line)
        if fence:
            if mark and mark[1].startswith(fence) and not line.strip(" `~"):
                fence = ""
            lines.append("")
        elif mark:
            fence = mark[1]
            lines.append("")
        else:
            lines.append(line)
    return lines


def slug_of(heading: str) -> str:
    """The name that GitHub gives a heading."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    text = re.sub(r"<[^>]+>|[*`]", "", text)
    return re.sub(r"[^\w\- ]", "", text.lower()).replace(" ", "-")


@cache
def anchors_of(path: Path) -> frozenset[str]:
    """Every name in a page that a link can lead to."""
    names, seen = set(), {}
    for line in read_prose(path):
        names.update(ANCHOR.findall(line))
        heading = HEADING.match(line)
        if heading:
            slug = slug_of(heading[1])
            count = seen.get(slug, 0)
            seen[slug] = count + 1
            names.add(f"{slug}-{count}" if count else slug)
    return frozenset(names)


def links_of(path: Path) -> list[tuple[int, str]]:
    """Each link of a page, with its line."""
    found = {}
    for number, line in enumerate(read_prose(path), 1):
        prose = re.sub(r"(`+)(?!`).*?(?<!`)\1(?!`)", "``", line)
        for pattern in (INLINE, PICTURE, ATTRIBUTE, AUTOLINK, REFERENCE):
            found.update({(number, link.strip("<>")): None for link in pattern.findall(prose)})
    return list(found)


def fault_in_fragment(target: Path, fragment: str) -> str:
    """What is wrong with the part behind `#`, or nothing."""
    lines = re.fullmatch(r"L(\d+)(?:-L(\d+))?", fragment)
    if lines and target.suffix != ".md":
        count = len(target.read_text(encoding="utf-8", errors="replace").splitlines())
        last = int(lines[2] or lines[1])
        return "" if last <= count else f"has {count} lines"
    if target.suffix != ".md" or fragment in anchors_of(target):
        return ""
    return "has no such heading"


def fault_in_file(root: Path, known: frozenset[Path], page: Path, link: str) -> str:
    """What is wrong with a link to a file of our own, or nothing."""
    name, _, fragment = link.partition("#")
    base = root if name.startswith("/") else page.parent
    target = (base / unquote(name).lstrip("/")).resolve() if name else page
    if target != root and target not in known:
        return "is not in the repository"
    return fault_in_fragment(target, unquote(fragment)) if fragment and target.is_file() else ""


def files_in(root: Path) -> list[Path]:
    """The files that Git knows, or all of them in an unpacked archive."""
    call = ["git", "-C", str(root), "ls-files", "-co", "--exclude-standard", "-z"]
    try:
        answer = subprocess.run(call, capture_output=True, check=True).stdout.decode()  # noqa: S603
    except (OSError, subprocess.CalledProcessError):
        return [path for path in root.rglob("*") if path.is_file()]
    return [root / name for name in answer.split("\0") if name and (root / name).is_file()]


def ask_outside(link: str) -> str:
    """What is wrong with an outside address, or nothing."""
    request = urllib.request.Request(link.partition("#")[0], headers=ASKING)  # noqa: S310 - links_of gives http only
    try:
        with urllib.request.urlopen(request, timeout=20):  # noqa: S310
            return ""
    except urllib.error.HTTPError as error:
        if error.code in UNKNOWN:
            print(f"unknown: {link} answers {error.code}")
            return ""
        return f"answers {error.code}"
    except (OSError, ValueError) as error:
        return f"cannot be reached: {error}"


def options() -> argparse.Namespace:
    """What a person asked for on the command line."""
    parser = argparse.ArgumentParser(description="Check the links in the Markdown files of a repository.")
    parser.add_argument("--network", action="store_true", help="ask for outside links as well")
    parser.add_argument("--except", dest="skipped", action="append", default=[], metavar="PATH")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    return parser.parse_args()


def pages_in(files: list[Path], skipped: list[Path]) -> list[Path]:
    """The Markdown files, without those that were left out."""
    pages = [path for path in files if path.suffix == ".md" and not path.is_symlink()]
    return [path for path in pages if not any(path.is_relative_to(name) for name in skipped)]


def faults_inside(root: Path, files: list[Path], links: list[tuple[Path, int, str]]) -> list[str]:
    """Each link to a file of our own that leads nowhere."""
    known = frozenset(files) | {parent for path in files for parent in path.parents}
    faults = []
    for page, line, link in links:
        if not re.match(r"[a-z][a-z0-9+.-]*:|\{", link):
            fault = fault_in_file(root, known, page, link)
            faults += [f"{page.relative_to(root)}:{line}: {link} {fault}"] if fault else []
    return faults


def addresses_in(root: Path, links: list[tuple[Path, int, str]]) -> dict[str, str]:
    """Each outside address, with the first place that names it."""
    outside: dict[str, str] = {}
    for page, line, link in links:
        if link.startswith(("http://", "https://")) and "://127.0.0.1" not in link:
            outside.setdefault(link, f"{page.relative_to(root)}:{line}")
    return outside


def faults_outside(outside: dict[str, str]) -> list[str]:
    """Each outside address that is gone."""
    with ThreadPoolExecutor(8) as pool:
        answers = list(pool.map(ask_outside, outside))
    return [f"{outside[link]}: {link} {fault}" for link, fault in zip(outside, answers, strict=True) if fault]


def main() -> int:
    """Look at every page, and say what is broken."""
    chosen = options()
    root = chosen.root.resolve()
    files = files_in(root)
    pages = pages_in(files, [root / name for name in chosen.skipped])
    links = [(page, line, link) for page in pages for line, link in links_of(page)]
    faults, outside = faults_inside(root, files, links), addresses_in(root, links)
    if chosen.network:
        faults += faults_outside(outside)
    print("\n".join(faults), end="\n" if faults else "")
    asked = "asked for" if chosen.network else "not asked for"
    print(f"links: {len(links)} in {len(pages)} pages, {len(outside)} outside ({asked}), {len(faults)} broken")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
