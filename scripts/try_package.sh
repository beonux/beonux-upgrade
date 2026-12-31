#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Build the package from the files of a release, install it, ask its program for the version, and
# take it away again. It changes the system, so it runs as root in a container of Arch Linux in CI.
#
#   scripts/try_package.sh FOLDER NAME VERSION PROGRAM
set -euo pipefail

from=$(cd "$1" && pwd) name=$2 version=$3 program=$4
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$from/PKGBUILD" "$from/$name-$version"*.tar.gz "$work"
depends=() makedepends=() checkdepends=()
# shellcheck source=/dev/null
. "$work/PKGBUILD"
pacman -Syu --needed --noconfirm "${depends[@]}" "${makedepends[@]}" "${checkdepends[@]}" > /dev/null
# makepkg refuses to be root.
chown -R nobody "$work"
(cd "$work" && runuser -u nobody -- env HOME="$work" makepkg)
# The container leaves manual pages out, and a person does not.
sed '/^NoExtract/d' "${PACMAN_CONF:-/etc/pacman.conf}" > "$work/pacman.conf"
pacman --config "$work/pacman.conf" -U --noconfirm "$work/$name-$version"-*.pkg.tar.*
test "$("$program" --version)" = "$program $version"
pacman -Qkk "$name"
pacman -Rn --noconfirm "$name"
if command -v "$program"; then
    echo "try_package.sh: the package left something behind" >&2
    exit 1
fi
echo "Arch Linux: $name $version was built, installed, asked and taken away"
