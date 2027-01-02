#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check an installation: exactly the files that belong there, and nothing that names another place.

    scripts/check_install.py STAGE PREFIX
"""

import re
import sys
from pathlib import Path

PROGRAMS = ("bin/beonux-upgrade", "bin/beonux-update")
UNDER_PREFIX = {
    *PROGRAMS,
    "share/licenses/beonux-upgrade/Apache-2.0.txt",
    "share/licenses/beonux-upgrade/MIT.txt",
    "share/licenses/beonux-upgrade/GPL-3.0-or-later.txt",
    "share/licenses/beonux-upgrade/LICENSE",
    "share/man/man8/beonux-update.8",
    "share/bash-completion/completions/beonux-upgrade",
    "share/fish/vendor_completions.d/beonux-upgrade.fish",
    "share/zsh/site-functions/_beonux-upgrade",
    "share/bash-completion/completions/beonux-update",
    "share/fish/vendor_completions.d/beonux-update.fish",
    "share/zsh/site-functions/_beonux-update",
    "share/man/man8/beonux-upgrade.8",
}
# systemd looks for these only here.
FIXED = {
    "usr/lib/repart.d/40-var-luks.conf",
    "usr/lib/systemd/system/beonux-failed-version.service",
    "usr/lib/systemd/system/beonux-health.service",
    "usr/lib/systemd/system/beonux-upgrade-check.service",
    "usr/lib/systemd/system/beonux-upgrade-check.timer",
    "usr/lib/sysupdate.d/20-root-verity.transfer",
    "usr/lib/sysupdate.d/25-root-verity-sig.transfer",
    "usr/lib/sysupdate.d/30-root.transfer",
    "usr/lib/sysupdate.d/90-uki.transfer",
}
NAMED = re.compile(r"[\w/]*/bin/beonux-up[a-z]+")


def faults_in(stage: Path, prefix: str) -> list[str]:
    """What is wrong with the files under `stage`."""
    home = prefix.strip("/")
    found = {str(path.relative_to(stage)) for path in stage.rglob("*") if path.is_file()}
    wanted = FIXED | {f"{home}/{name}" for name in UNDER_PREFIX}
    if found != wanted:
        return [f"missing {sorted(wanted - found)}, not expected {sorted(found - wanted)}"]
    faults = [f"{name} cannot be run" for name in PROGRAMS if not (stage / home / name).stat().st_mode & 0o100]
    for name in sorted(FIXED):
        for place in NAMED.findall((stage / name).read_text(encoding="utf-8")):
            if not (stage / place.strip("/")).is_file():
                faults.append(f"{name} names {place}, and nothing is there")
    return faults


def main() -> int:
    """Check the installation that the command line names."""
    stage, prefix = Path(sys.argv[1]), sys.argv[2]
    faults = faults_in(stage, prefix)
    count = len(UNDER_PREFIX | FIXED)
    print("\n".join(faults) if faults else f"installation in {prefix}: {count} files, each place that they name is there")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
