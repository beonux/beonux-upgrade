<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Packaging beonux-upgrade

For people who make a package for a distribution. Nothing is released yet; the addresses below are those that a release will have. [`pkg/arch`](../pkg/arch/PKGBUILD) has a recipe for Arch Linux. Each release trial builds it in a clean Arch Linux, installs it, asks the program for its version and takes it away again.

There is no recipe for Debian, Fedora, Homebrew or Nix, and no container image, on purpose. Such a package would do harm:

- `/usr/lib/repart.d` tells systemd which partitions a disk should have. `systemd-repart` reads it at each start, so our file could enlarge or add a partition on a computer that never asked for Beonux.
- `/usr/lib/sysupdate.d` tells `systemd-sysupdate` where a new system comes from. Elsewhere it would offer the images of Beonux as updates of that system.
- Without these two folders nothing is left: every command reads or changes the two copies of Beonux on the disk.

A release has no finished program to download, for that reason too. On Beonux it comes with the image, which builds it from this source for its own processors; anywhere else it has nothing to work on.

It is not on crates.io for the same reason: `cargo install` would bring a program without the files that it needs. Whoever ports Beonux itself to another base finds what has to change in [ARCHITECTURE.md](ARCHITECTURE.md).

## What you take

| File | What it is |
| :--- | :--- |
| `beonux-upgrade-VERSION.tar.gz` | The source, as Git has it at the tag |
| `beonux-upgrade-VERSION-crates.tar.gz` | The one crate it needs, our own, for a build without a network. It unpacks over the source |
| `beonux-upgrade-VERSION.spdx.json` | The list of parts, SPDX 2.3 |
| `beonux-upgrade-VERSION.cdx.json` | The same list as CycloneDX 1.6, for programs that read that |
| `PKGBUILD` | The recipe, with the checksums of this release |
| `SHA256SUMS` | The checksums of all of them |

## Check where it comes from

The owner's signature, the checksums and the build on GitHub can each be checked: [VERIFYING.md](VERIFYING.md) shows how, and [KEYS.asc](../KEYS.asc) has the keys.

## Licence

Beonux Upgrade is licensed under `GPL-3.0-or-later`. The package installs the full text and the MIT and Apache 2.0 texts for the linked beonux-decisions crate.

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
| `/usr/share/bash-completion/completions/`, `/usr/share/fish/vendor_completions.d/`, `/usr/share/zsh/site-functions/` | What each shell offers on Tab |
| `/usr/share/licenses/beonux-upgrade/` | The licences |
| `/usr/lib/systemd/system/` | Three services and a timer |
| `/usr/lib/sysupdate.d/` | Where updates come from, and where they go |
| `/usr/lib/repart.d/` | Gives the partition with the files of a person the rest of the disk |

The first four rows follow `PREFIX`, which is `/usr/local` unless you name another. systemd looks for the others only where they are, so those stay there, and the services get the prefix written into them. `make verify-install` compares an installation with this list under two prefixes, and looks that `make uninstall` leaves nothing behind.

No service is enabled by the package. The image of Beonux does that.

## Tests

`make test-package` needs only Cargo, and no network once the crate is there. `make test` needs Python 3 and Git as well. Neither needs root or a disk.
