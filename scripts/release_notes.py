#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Write the text that stands beside the files of a release.

    scripts/release_notes.py NAME VERSION [GENERATED]

The highlights come from CHANGELOG.md, two to four of them. GENERATED is what
GitHub writes about the merged changes (`gh api repos/…/releases/generate-notes`);
without it this is a trial, and that part says so. The checksums come from dist/,
or from the folder that DIST names.
"""

import os
import re
import sys
from pathlib import Path


def highlights(changelog: str, version: str, trial: bool) -> list[str]:
    """The highlights of this version. A trial also takes those that have no version yet."""
    if not trial and not re.search(rf"^## \[{re.escape(version)}\] - \d{{4}}-\d\d-\d\d$", changelog, re.M):
        raise SystemExit(f"CHANGELOG.md: the heading of {version} has no day, such as 2026-12-31. Give it its day.")
    wanted = [version] + ["Unreleased"] * trial
    parts = dict(re.findall(r"^## \[([^]]+)\][^\n]*\n(.*?)(?=^## |\Z)", changelog, re.M | re.S))
    section = next((parts[name] for name in wanted if "### Highlights\n" in parts.get(name, "")), "")
    found = re.findall(r"^\* \*\*[^*]+\*\*: .+$", section.partition("### Highlights\n")[2].partition("\n#")[0], re.M)
    if not 2 <= len(found) <= 4:
        raise SystemExit(f"CHANGELOG.md: {version} has {len(found)} highlights, and a release has two to four")
    return found


def notes(name: str, version: str, generated: str | None, folder: Path = Path()) -> str:
    """The whole text."""
    changed, _, link = (generated or "").partition("**Full Changelog**")
    changed = re.sub(r"<!--.*?-->", "", changed, flags=re.S).strip()
    first = highlights((folder / "CHANGELOG.md").read_text(encoding="utf-8"), version, generated is None)
    sums = (folder / os.environ.get("DIST", "dist") / "SHA256SUMS").read_text(encoding="utf-8").strip()
    return "\n\n".join([
        "## Highlights ⭐️", "\n".join(first),
        changed or "## What's Changed\n\nGitHub fills this in for a signed tag.",
        "## Checksums", "SHA-256 of every asset attached to this release:", f"```text\n{sums}\n```",
        f"**Full Changelog**{link.rstrip()}" if link else f"**Full Changelog**: a trial of {name} {version}",
    ]) + "\n"


if __name__ == "__main__":
    print(notes(*sys.argv[1:3], Path(sys.argv[3]).read_text(encoding="utf-8") if sys.argv[3:] else None), end="")
