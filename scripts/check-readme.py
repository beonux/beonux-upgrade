# SPDX-License-Identifier: MIT
"""Validate the primary README without depending on external services."""
import re
from pathlib import Path

EXPECTED = ['Contents',
 'Install',
 'Requirements',
 'Quick Start',
 'The beonux-upgrade ecosystem',
 'Capabilities at a glance',
 'Ecosystem comparison',
 'Benchmarks',
 'Features',
 'Configuration',
 'Examples',
 'When not to use beonux-upgrade',
 'Development',
 'Security',
 'Documentation',
 'Stability guarantees',
 'License']
text = Path("README.md").read_text(encoding="utf-8")
if re.findall(r"^## (.+)$", text, re.M) != EXPECTED:
    raise SystemExit("Check the heading order against README-TEMPLATE.md")
if re.search(r"{{[A-Z0-9_]+}}", text):
    raise SystemExit("Unfilled template field")
anchors = {re.sub(r"[^a-z0-9 -]", "", title.lower()).replace(" ", "-")
           for title in re.findall(r"^#+ (.+)$", text, re.M)}
for url in re.findall(r'(?:\]\(|href=")([^")]+)', text):
    if url.startswith(("https://", "http://127.0.0.1:")):
        continue
    path, _, fragment = url.partition("#")
    if (path and not Path(path).exists()) or (not path and fragment not in anchors):
        raise SystemExit(f"Missing README target {url}")
images = re.findall(r'<img src="([^"]+)" alt="([^"]+)"', text)
if len(images) != text.count("<img ") or len(images) < 8:
    raise SystemExit("Check logo, badges, demo and alternative text")
for url, alt in images:
    if not url.startswith(("https://cloudcdn.pro/", "https://img.shields.io/")):
        raise SystemExit(f"Unexpected image source for {alt}")
if 'demo-1200-0.0.1.webp"' not in text.partition("## Contents")[0]:
    raise SystemExit("The desktop tour belongs above Contents")

for guide in ("docs/BENCHMARKS.md", "docs/COMPARISON.md"):
    page = Path(guide)
    for target in re.findall(r"\]\(([^)]+)\)", page.read_text(encoding="utf-8")):
        if target.startswith(("https://", "http://", "#")):
            continue
        if not (page.parent / target.partition("#")[0]).exists():
            raise SystemExit(f"Missing link in {guide} to {target}")
