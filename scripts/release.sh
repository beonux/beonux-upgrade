#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

# Write the files of a release into dist/, or into the folder that DIST names. It sends nothing
# anywhere: release.yml does that, and only for a signed tag.
#
#   scripts/release.sh NAME source     the source, the crate it needs without a network, and the list of parts
#   scripts/release.sh NAME sums       the checksums, and the package recipe with the right ones
#   scripts/release.sh NAME notes      prints the text beside the files; behind it the file with what
#                                      GitHub says about the merged changes, or nothing for a trial
#
# The same commit gives the same archives.
set -euo pipefail

name=$1 part=$2
cd "$(dirname "$0")/.."
version=$(python3 -I scripts/check_versions.py --print)
dist=${DIST:-dist}
mkdir -p "$dist"

case $part in
source)
    git archive --format=tar --prefix="$name-$version/" HEAD | gzip -n -9 > "$dist/$name-$version.tar.gz"
    python3 -I scripts/sbom.py > "$dist/$name-$version.spdx.json"
    python3 -I scripts/cyclonedx.py "$name" "$version" < "$dist/$name-$version.spdx.json" > "$dist/$name-$version.cdx.json"
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    # This archive unpacks over the source, and tells Cargo where to look.
    mkdir -p "$work/$name-$version/.cargo"
    cargo vendor --locked --versioned-dirs "$work/$name-$version/vendor" 2> /dev/null |
        sed 's|^directory = .*|directory = "vendor"|' > "$work/$name-$version/.cargo/config.toml"
    grep -q '^directory = "vendor"$' "$work/$name-$version/.cargo/config.toml"
    tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$(git log -1 --format=%ct)" \
        -C "$work" -cf - "$name-$version" | gzip -n -9 > "$dist/$name-$version-crates.tar.gz"
    ;;
sums)
    source=$(sha256sum "$dist/$name-$version.tar.gz" | cut -d' ' -f1)
    crates=$(sha256sum "$dist/$name-$version-crates.tar.gz" | cut -d' ' -f1)
    sed "s|^sha256sums=.*|sha256sums=('$source' '$crates')|" pkg/arch/PKGBUILD > "$dist/PKGBUILD"
    cd "$dist"
    rm -f SHA256SUMS
    sha256sum -- * > SHA256SUMS
    sha256sum -c SHA256SUMS
    ;;
notes)
    python3 -I scripts/release_notes.py "$name" "$version" "${@:3}"
    ;;
*)
    echo "release.sh: no part called $part" >&2
    exit 2
    ;;
esac
