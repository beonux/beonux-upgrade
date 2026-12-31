<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Packaging beonux-upgrade

For people who make a package for a distribution. Nothing is released yet; the addresses below are those that a release will have. [`pkg/arch`](../pkg/arch/PKGBUILD) has a recipe for Arch Linux. Each release trial builds it in a clean Arch Linux, installs it, asks the program for its version and takes it away again.

There is no recipe for Debian, Fedora, Homebrew or Nix, and no container image, on purpose: the program changes the partitions of Beonux and has nothing to update elsewhere. It is not on crates.io for the same reason.

## What you take

| File | What it is |
| :--- | :--- |
| `beonux-upgrade-VERSION.tar.gz` | The source, as Git has it at the tag |
| `beonux-upgrade-VERSION-crates.tar.gz` | The one crate it needs, our own, for a build without a network. It unpacks over the source |
| `beonux-upgrade-VERSION.spdx.json` | The list of parts, SPDX 2.3 |
| `PKGBUILD` | The recipe, with the checksums of this release |
| `SHA256SUMS` | The checksums of all of them |

## Check where it comes from

The tag is signed with the owner's key. The keys that count are those of [the owner's account on GitHub](https://github.com/sebastienrousseau.keys).

```sh
git tag -v v0.0.1
sha256sum -c SHA256SUMS
gh attestation verify beonux-upgrade-0.0.1.tar.gz --repo beonux/beonux-upgrade
```

The last line asks GitHub whether our release workflow built the file.

## Licence

`MIT OR Apache-2.0`, both in `LICENSES/`.

## Build it

Rust 1.85 or later is all it takes.

```sh
make build
make test-package
make install PREFIX=/usr DESTDIR=/the/folder/of/your/package
```

| File | Why there |
| :--- | :--- |
| `/usr/bin/beonux-upgrade`, `/usr/bin/beonux-update` | The programs |
| `/usr/share/man/man8/` | Their manual pages |
| `/usr/share/licenses/beonux-upgrade/` | The licences |
| `/usr/lib/systemd/system/` | Three services and a timer |
| `/usr/lib/sysupdate.d/` | Where updates come from, and where they go |
| `/usr/lib/repart.d/` | Gives the partition with the files of a person the rest of the disk |

The first three follow `PREFIX`, which is `/usr/local` unless you name another. systemd looks for the others only where they are, so those stay there, and the services get the prefix written into them. `make verify-install` compares an installation with this list under two prefixes, and looks that `make uninstall` leaves nothing behind.

No service is enabled by the package. The image of Beonux does that.

## Tests

`make test-package` needs only Cargo, and no network once the crate is there. `make test` needs Python 3 and Git as well. Neither needs root or a disk.
