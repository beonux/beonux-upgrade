# SPDX-License-Identifier: MIT
"""Check that every diagram follows DIAGRAM-STANDARD.md of the pinned standards."""

import re
from pathlib import Path

KINDS = ("flowchart TB", "flowchart LR", "sequenceDiagram", "stateDiagram-v2", "erDiagram", "xychart-beta")
BLOCK = re.compile(r"^```mermaid\n(.*?)^```\n(.*?)(?=^#|^```|\Z)", re.M | re.S)
SKIPPED = {"build", "node_modules", "target"}
DRAWN = re.compile(r"[┌┐┘╔╗╚╝]|\+-{2,}\+")


def faults(text):
    """Name what is wrong with the diagrams of one page."""
    for number, (diagram, below) in enumerate(BLOCK.findall(text), 1):
        if not re.sub(r"\A%%\{.*\}%%\n", "", diagram).startswith(KINDS):
            yield f"diagram {number} is not a kind the standard names"
        if "stroke-dasharray" in diagram:
            yield f"diagram {number} has a dashed border"
        for part in (f"Figure {number}. ", "Legend:", "Terms & units:"):
            if part not in below:
                yield f"diagram {number} lacks '{part.strip()}' below it"
    if text.count("```mermaid") != len(BLOCK.findall(text)):
        yield "a diagram has no end"
    if DRAWN.search(text):
        yield "a box is drawn with characters; use Mermaid"


pin = Path(".standards-version").read_text(encoding="utf-8")
if not re.fullmatch(r"v\d+\.\d+\.\d+\n[0-9a-f]{40}\n", pin):
    raise SystemExit(".standards-version needs a release and its commit")
pages = [
    page
    for page in sorted(Path().rglob("*.md"))
    if not any(part in SKIPPED or part.startswith(".") for part in page.parts[:-1])
]
found = [f"{page}: {fault}" for page in pages for fault in faults(page.read_text(encoding="utf-8"))]
if found:
    raise SystemExit("\n".join(found))
