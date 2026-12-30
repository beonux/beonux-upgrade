<!-- SPDX-License-Identifier: MIT -->

<p align="center">
  <img src="https://cloudcdn.pro/beonux-icons/v1/logos/beonux-icons.svg" alt="Beonux b logo" width="128" />
</p>

<h1 align="center">beonux-upgrade</h1>

<p align="center">
  See what booted, inspect the services that started and find out what must pass before Beonux accepts an update.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-upgrade/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-upgrade/ci.yml?event=pull_request&amp;style=for-the-badge&amp;logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-upgrade/tree/main"><img src="https://img.shields.io/badge/source-v0.0.1-fc8d62?style=for-the-badge&amp;logo=github" alt="Source v0.0.1" height="28" /></a>
  <a href="DEVELOPMENT.md"><img src="https://img.shields.io/badge/docs-guide-4349C8?style=for-the-badge&amp;labelColor=555555&amp;logo=readthedocs" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-upgrade"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-upgrade?style=for-the-badge&amp;label=OpenSSF%20Scorecard&amp;logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="https://www.bestpractices.dev/projects/19076"><img src="https://img.shields.io/cii/percentage/19076?style=for-the-badge&amp;label=OpenSSF%20Best%20Practices&amp;logo=openssf" alt="OpenSSF Best Practices" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg?style=for-the-badge" alt="License: MIT" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Rust-93450a.svg?style=for-the-badge&amp;logo=linux" alt="Rust" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/beonux-shell/v1/images/demo-1200-0.0.1.webp" alt="Beonux Shell on niri. Open the launcher and control centre, then switch from Dusk to Porcelain." width="100%" />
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

The image provides its own control command. This repository contains the Rust preview and systemd definitions. Build it locally to inspect the interface without replacing the installed command.

```sh
git clone --branch feat/v0.0.1 https://github.com/beonux/beonux-upgrade.git
cd beonux-upgrade
```

---

## Requirements

Build with Git, Make, Python 3, Rust 1.85 or later, Cargo and Clippy. For meaningful diagnostics use a Beonux test system with systemd, util-linux and iproute2. The control program has no third-party Rust dependencies. The service expects /usr/bin/beonux-upgrade. Use PREFIX=/usr when packaging the units in a staging directory.

---

## Quick Start

```sh
make build
./target/release/beonux-upgrade --help
./target/release/beonux-upgrade status
```

Read the image version, boot entry count and recovery status first. The command examines the current host. Without administrator rights it says that it may not look at the boot entries. Missing image metadata appears as `unknown`. Use a Beonux guest to check a specific build.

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
| [beonux-calendar](https://github.com/beonux/beonux-calendar) | Calendar, kept in one file on the computer. In preparation. | Apps |
| [beonux-clock](https://github.com/beonux/beonux-clock) | Clock: world times, alarms, a stopwatch and timers. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Updates | Check the running version and the next boot | Integration testing |
| System image | Choose a CPU profile and inspect the protected system files | Build recipe |
| Live USB | Try the desktop before choosing a disk | Preview |

---

## Ecosystem comparison

| Project | Start here for | What you get | What you need |
| :--- | :---: | :---: | :---: |
| Rust preview | Checking status | Local diagnostics | Cargo |
| Image wrapper | Reviewing update execution | systemd-sysupdate calls | A provisioned test image |

See [the comparison](docs/COMPARISON.md) for the evidence and limits.

---

## Benchmarks

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| Failed boot to fallback | No verified recovery time | An isolated VM with two bootable entries |

See [how to measure it](docs/BENCHMARKS.md).

---

## Features

### A new boot has to earn your trust

The boot entry starts with three tries. The upgrade utility requires a check for failed units and a check for listening sockets outside loopback. It reports dm-verity, the greeter and the firewall separately as advisory checks. The aim is to keep a working entry available if a new boot cannot pass these checks.

Those tests cannot tell whether the screen works or whether you can sign in. Before calling a build recoverable, check the previous entry, force a failed trial in a disposable VM and verify that the next successful boot returns to your files.

### A version that failed is not offered again

When a new version does not pass its trial, the computer returns to the one before it. `health` writes which version it was and what kept it from passing to `/var/lib/beonux/failed-version`, or `note` does at the next start, if the new version stopped too early. `check` then leaves that version out, `status` and `beonux-update` name it, and the version after it is offered as usual. To try the same version once more, name it: `beonux-upgrade apply --version 0.0.2`. The note goes away when that version passes.

### Two signatures on an update

`apply` installs an update only when two signatures on its list of files are right: the OpenPGP one, which systemd-sysupdate checks, and one with ML-DSA-87 (FIPS 204), which a quantum computer cannot forge. The public key for the second one is `/usr/share/beonux/keys/update-key.pem`, or `/etc/beonux/update-key.pem` if you put another one there. With a wrong second signature nothing is installed, and `apply` ends with status 3. If the signature cannot be fetched, nothing is installed either, and the status is 4. An image without such a key, such as a development build, checks the first signature only.

### Know what the command did

Use `status` to inspect boot entries, `recovery status` to check the recovery image and `verify` to see which health checks passed. The separate image utility, `beonux-ctl`, has a different interface.

**Preview an update** with `check --dry-run` and `apply --dry-run`. These commands show what systemd-sysupdate would run. They cannot confirm that a release exists or that it will boot. On a disposable test image, inspect `rollback --dry-run` before changing the boot default. The recovery image has its own upgrade command. Verify its source and digest independently before replacing it.

---

## Configuration

Read [the boot counter](systemd/sysupdate.d/90-uki.transfer), [root transfer](systemd/sysupdate.d/30-root.transfer) and [health service](systemd/system/beonux-health.service) together. The source image declares a separate `usr` partition while these transfer definitions target `root`. Verify the mapping and release payloads before enabling updates.

---

## Examples

On the test host, compare what the utility reports with the underlying services.

```sh
./target/release/beonux-upgrade status --json
./target/release/beonux-upgrade recovery status
./target/release/beonux-upgrade check --dry-run
./target/release/beonux-upgrade apply --dry-run
./target/release/beonux-upgrade verify
bootctl list
systemctl status beonux-health.service
ss -tulnp
```

A missing `ss` is an unknown result. A successful empty listing describes a single moment. It cannot establish a permanent network policy.

---

## When not to use beonux-upgrade

Do not use this preview to update your only computer or to recover personal files. Boot selection and data backups solve different problems.

---

## Development

```sh
make test
```

Record the image hashes, entry names and boot counters before and after every trial. Keep the VM console log. Repeat with an unavailable greeter and a failed service. Verify a successful fallback and an unchanged test file before reporting a recovery time.

---

## Security

Inspect the update source, image identity and signing policy independently. The [interactive update wrapper](bin/beonux-update) offers a one-boot trial, confirmation and rollback. Choose the separate developer-tools action to update mise runtimes and refresh the search index.

Use [beonux-upgrade security policy](SECURITY.md) for vulnerability reports. Keep sensitive findings out of public issues.

---

## Documentation

- [CLI implementation](src/main.rs) and [argument handling](src/lib.rs)
- [Transfer definitions](systemd/sysupdate.d/)
- [systemd boot assessment](https://systemd.io/AUTOMATIC_BOOT_ASSESSMENT/)
- [Desktop tour and full-size screenshots](https://github.com/beonux/beonux-shell/tree/main#see-it-in-action)
- [Beonux organisation](https://github.com/beonux)

---

## Stability guarantees

The command set and output are preview interfaces. Avoid parsing human-readable output for unattended upgrades.

---

## License

The [MIT licence](LICENSE) covers this repository’s original work. The [Beonux Icons licence](https://github.com/beonux/beonux-icons/blob/main/LICENSE) sets separate terms for artwork. Third-party assets retain their own notices.
