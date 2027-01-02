<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="https://cloudcdn.pro/beonux-icons/v1/logos/beonux-icons.svg" alt="Beonux b logo" width="128" />
</p>

<h1 align="center">beonux-upgrade</h1>

<p align="center">
  Try a new version of Beonux beside the one you use. If it does not start, the computer starts the one before. We have tested this in virtual computers.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-upgrade/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-upgrade/ci.yml?event=pull_request&amp;style=for-the-badge&amp;logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-upgrade/tree/main"><img src="https://img.shields.io/badge/source-v0.0.1-fc8d62?style=for-the-badge&amp;logo=github" alt="Source v0.0.1" height="28" /></a>
  <a href="DEVELOPMENT.md"><img src="https://img.shields.io/badge/docs-guide-4349C8?style=for-the-badge&amp;labelColor=555555&amp;logo=readthedocs" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-upgrade"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-upgrade?style=for-the-badge&amp;label=OpenSSF%20Scorecard&amp;logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="https://www.bestpractices.dev/projects/19076"><img src="https://img.shields.io/cii/percentage/19076?style=for-the-badge&amp;label=OpenSSF%20Best%20Practices&amp;logo=openssf" alt="OpenSSF Best Practices" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg?style=for-the-badge" alt="License: GPL-3.0-or-later" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Rust-93450a.svg?style=for-the-badge&amp;logo=linux" alt="Rust" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/beonux-shell/v1/images/demo-1200-0.0.1.webp" alt="The Beonux desktop: the launcher and the control centre open, then the colours change from dark to light." width="100%" />
</p>

---

## Contents

**Getting started**

- [Install](#install)
- [Requirements](#requirements)
- [Quick Start](#quick-start)

**The beonux-upgrade ecosystem**

- [The beonux-upgrade ecosystem](#the-beonux-upgrade-ecosystem)

**Desktop reference**

- [Capabilities at a glance](#capabilities-at-a-glance)
- [Ecosystem comparison](#ecosystem-comparison)
- [Benchmarks](#benchmarks)
- [Features](#features)
- [Configuration](#configuration)
- [Examples](#examples)

**Operational**

- [When not to use beonux-upgrade](#when-not-to-use-beonux-upgrade)
- [Development](#development)
- [Security](#security)
- [Documentation](#documentation)
- [Stability guarantees](#stability-guarantees)
- [License](#license)

---

## Install

The image of Beonux contains both programs. [Releases](https://github.com/beonux/beonux-upgrade/releases) holds the files of each version, once there is one. To build them yourself:

```sh
git clone https://github.com/beonux/beonux-upgrade.git
cd beonux-upgrade
make build
sudo make install
```

`sudo make uninstall` takes everything away again. [Packaging](docs/PACKAGING.md) has a recipe for Arch Linux.

---

## Requirements

To build: Rust 1.85 or later and Make. To run: systemd, openssl, curl, iproute2, Bash and Python 3, on a system that is laid out like Beonux. The only crate it uses is our own. [Each has its reason](docs/DEPENDENCIES.md).

---

## Quick Start

```sh
beonux-update                        # a menu: look for an update, keep it, go back
sudo beonux-upgrade status           # what runs, and what is on the disk
beonux-upgrade apply --dry-run       # what an update would do
```

[The user manual](docs/USER-MANUAL.md) goes through an update step by step.

---

## The beonux-upgrade ecosystem

Start with the [Beonux website](https://beonux.com/) for a tour of the desktop, or read the [USB guide](https://github.com/beonux/beonux-core/blob/main/docs/LIVE-ISO.md) to try it on your computer.

| Component | Purpose | Use case |
| :--- | :--- | :--- |
| [beonux.github.io](https://github.com/beonux/beonux.github.io) | The website, beonux.com. | Discover |
| [beonux-wiki](https://github.com/beonux/beonux-wiki) | The handbook, from the first start to troubleshooting. | Discover |
| [beonux-typography](https://github.com/beonux/beonux-typography) | How Beonux uses type, as a website in English and French. | Discover |
| [beonux-core](https://github.com/beonux/beonux-core) | The system image, its installer and its image tests. | Install |
| [beonux-mac](https://github.com/beonux/beonux-mac) | A Mac app that puts Beonux beside macOS. In preparation. | Install |
| [beonux-iso](https://github.com/beonux/beonux-iso) | The earlier builder of a live USB key. Archived: beonux-core does this now. | Install |
| [beonux-calamares](https://github.com/beonux/beonux-calamares) | The earlier graphical installer. Archived: beonux-core does this now. | Install |
| [beonux-shell](https://github.com/beonux/beonux-shell) | The top bar, dock, launcher, control centre and lock screen. | Desktop |
| [beonux-makiniri](https://github.com/beonux/beonux-makiniri) | The window manager of Beonux, and a Mac app with the same layout. | Desktop |
| [beonux-settings](https://github.com/beonux/beonux-settings) | System Settings, one app for every setting. | Desktop |
| [beonux-ai](https://github.com/beonux/beonux-ai) | The offline assistant, off until you turn it on. | Desktop |
| [beonux-fonts](https://github.com/beonux/beonux-fonts) | Beonux Sans, its terminal cut, and fonts for other languages. | Desktop |
| [beonux-icons](https://github.com/beonux/beonux-icons) | The icons, for light and dark. | Desktop |
| [beonux-wallpapers](https://github.com/beonux/beonux-wallpapers) | The wallpapers, each for light and dark. | Desktop |
| [beonux-plymouth](https://github.com/beonux/beonux-plymouth) | The picture while the computer starts. | Desktop |
| [beonux-common](https://github.com/beonux/beonux-common) | The code that the Beonux apps share. In preparation. | Apps |
| [beonux-preview](https://github.com/beonux/beonux-preview) | Pictures and PDF files. In preparation. | Apps |
| [beonux-video](https://github.com/beonux/beonux-video) | Video Player. In preparation. | Apps |
| [beonux-music](https://github.com/beonux/beonux-music) | Audio Player. In preparation. | Apps |
| [beonux-terminal](https://github.com/beonux/beonux-terminal) | Terminal, for people who type commands. In preparation. | Apps |
| [beonux-calculator](https://github.com/beonux/beonux-calculator) | Calculator, with exact fractions, units and a list of sums. In preparation. | Apps |
| [beonux-app-store](https://github.com/beonux/beonux-app-store) | Apps: find and get what does a task. In preparation. | Apps |
| [beonux-calendar](https://github.com/beonux/beonux-calendar) | Calendar, kept in one file on the computer. In preparation. | Apps |
| [beonux-clock](https://github.com/beonux/beonux-clock) | Clock: world times, alarms, a stopwatch and timers. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-inventory](https://github.com/beonux/beonux-inventory) | Search everything that Beonux is made of. | System |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Updates | Install a version beside this one and try it once. If it does not start, the computer starts the one before | Tested on a virtual computer |
| Signatures | Two of them, by two methods, before anything is written | Tested on a virtual computer |
| Recovery system | Replace it in one step | Tested; the image does not contain one yet |

---

## Ecosystem comparison

| Program | For | What it does |
| :--- | :--- | :--- |
| `beonux-update` | People | Asks what to do, in English and French |
| `beonux-upgrade` | Scripts, and the program above | One command for each step, with answers in JSON |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | A computer that does not start | Repairs it from a USB key |

[The comparison](docs/COMPARISON.md) has other systems beside it.

---

## Benchmarks

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| Read the list of an update | 0.8 µs | Ryzen AI 9 HX 370, 31 December 2026 |
| Choose the way back | 0.2 µs | The same |

Not measured yet: the time from a failed start back to the version before. See [how to measure](docs/BENCHMARKS.md).

---

## Features

### A new boot has to earn your trust

The boot entry starts with three tries. A new version passes when no service has failed and the login screen has run for ten seconds without a restart. `beonux-upgrade health` watches for this at each start, for a minute at most. If the version does not pass, the computer goes back to the one before.

The trial cannot tell whether the picture is right or whether you can sign in. `beonux-upgrade verify` looks at more things: dm-verity, the login screen, the firewall and listening sockets. It only reports, and decides nothing about the trial.

### A version that failed is not offered again

When a new version does not pass its trial, the computer returns to the one before it. `health` writes which version it was and what kept it from passing to `/var/lib/beonux/failed-version`, or `note` does at the next start, if the new version stopped too early. `check` then leaves that version out, `status` and `beonux-update` name it, and the version after it is offered as usual. To try the same version once more, name it: `sudo beonux-upgrade apply --version 0.0.2`. The note goes away when that version passes.

### Two signatures on an update

`apply` installs an update only when two signatures on its list of files are right: the OpenPGP one, which systemd-sysupdate checks, and one with ML-DSA-87 (FIPS 204), which a quantum computer cannot forge. The public key for the second one is `/usr/share/beonux/keys/update-key.pem`, or `/etc/beonux/update-key.pem` if you put another one there. With a wrong second signature nothing is installed, and `apply` ends with status 3. If the signature cannot be fetched, nothing is installed either, and the status is 4. Status 6 says that there is no room, and 7 that another change is at work: only one runs at a time. An image without such a key installs no update at all, and the status is 1.

### Know what the command did

Use `status` to inspect boot entries, `recovery status` to check the recovery image and `verify` to see which health checks passed. The separate image utility, `beonux-ctl`, has a different interface.

**Preview an update** with `check --dry-run` and `apply --dry-run`. These commands show what systemd-sysupdate would run. They cannot confirm that a release exists or that it will boot. On a disposable test image, inspect `rollback --dry-run` before changing the boot default. `beonux-upgrade recovery upgrade --source FILE --version VERSION` replaces the recovery system. Add `--sha256 SUM` with a checksum that you have from a source you trust, and `--dry-run` to see what it would do.

---

## Configuration

There is no settings file of our own. [The transfer files](systemd/sysupdate.d/) say where an update comes from and which partition each part goes to, and a file of the same name in `/etc/sysupdate.d/` counts more. `/etc/beonux/update-key.pem` replaces the key for the second signature.

---

## Examples

```sh
sudo beonux-upgrade status --json
sudo beonux-upgrade check --json
sudo beonux-upgrade verify
beonux-upgrade rollback --dry-run
```

`beonux-upgrade --help` and `beonux-update --help` name every command and option. The manual pages say the same on other systems; Beonux itself has no `man`.

---

## When not to use beonux-upgrade

On another system than Beonux: it expects its partitions. And it is no backup: it keeps two versions of the system and one copy of your files.

---

## Development

```sh
make test
make coverage
```

[The guide](DEVELOPMENT.md) lists every command and what it needs. `.devcontainer/` has the tools.

---

## Security

Nothing is installed without two right signatures, a new version has to pass a trial, and no program listens on the network. [The threat model](docs/THREAT_MODEL.md) says what is covered and what is not.

Report a weakness [privately](SECURITY.md); you get an answer within 14 days.

---

## Documentation

- [User manual](docs/USER-MANUAL.md). Its page in the Beonux handbook is prepared and has no address yet.
- [Architecture](docs/ARCHITECTURE.md), and [decisions](docs/adr)
- [Packaging, for distributions](docs/PACKAGING.md)
- [Dependencies, each with its reason](docs/DEPENDENCIES.md)
- [The guide for developers](DEVELOPMENT.md), and [the plan](docs/IMPLEMENTATION-PLAN.md)
- [How to contribute](CONTRIBUTING.md), and [where to ask](SUPPORT.md)
- [Beonux organisation](https://github.com/beonux)

---

## Stability guarantees

None before the first release: everything can change. From then on the changelog names whatever stops working as before: a command, an option, a status at the end, or a field in the JSON. The oldest Rust that builds it is the one of Debian Stable, and CI tests that.

---

## License

Beonux Upgrade is under [GPL 3.0 or later](LICENSE). The tools around it, such as tests and scripts, are under [MIT](LICENSES/MIT.txt) or [Apache 2.0](LICENSES/Apache-2.0.txt), as you prefer. The [Beonux Icons licence](https://github.com/beonux/beonux-icons/blob/main/LICENSE) sets separate terms for artwork.
