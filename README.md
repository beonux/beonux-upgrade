<!-- SPDX-License-Identifier: MIT -->

<p align="center">
  <img src="https://raw.githubusercontent.com/beonux/.github/main/assets/beonux-org-avatar.png" alt="beonux-upgrade logo" width="128" />
</p>

<h1 align="center">beonux-upgrade</h1>

<p align="center">
  Atomic A/B OS and recovery-partition upgrader with health-check gating and automatic systemd-boot rollback for Beonux OS.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-upgrade/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-upgrade/ci.yml?branch=feat%2Fv0.0.1&style=for-the-badge&logo=github" alt="CI Build" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-4349C8.svg?style=for-the-badge" alt="License: MIT" height="28" /></a>
  <img src="https://img.shields.io/badge/Rust-1.85%2B-dea584.svg?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.85+" height="28" />
  <img src="https://img.shields.io/badge/version-v0.0.1-9CA2FF.svg?style=for-the-badge" alt="Version v0.0.1" height="28" />
</p>

---

## Contents

- [Install](#install)
- [Requirements](#requirements)
- [Quick Start](#quick-start)
- [Capabilities at a glance](#capabilities-at-a-glance)
- [When not to use beonux-upgrade](#when-not-to-use-beonux-upgrade)
- [Development](#development)
- [Security](#security)
- [Stability guarantees](#stability-guarantees)
- [License](#license)

---

## Install

```bash
git clone https://github.com/beonux/beonux-upgrade.git
cd beonux-upgrade
cargo build --release
```

## Requirements

- Rust toolchain 1.85+ (`cargo`, `clippy`)
- `systemd-sysupdate`, `systemd-boot`, and `bash`

## Quick Start

```bash
make test
```

## Capabilities at a glance

| Component | Purpose |
| :--- | :--- |
| `src/` | Rust CLI for staging and verifying A/B updates |
| `bin/beonux-update` | Atomic update wrapper with recovery-slot verification |
| `systemd/` | `beonux-health.service` boot-success gating |

## When not to use beonux-upgrade

- On traditional mutable single-root Linux distributions without A/B `systemd-boot` slots.

## Development

See [`DEVELOPMENT.md`](DEVELOPMENT.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md). All work happens on `feat/v<next-version>` branches and must pass `make test` before merge.

## Security

See [`SECURITY.md`](SECURITY.md) for private vulnerability reporting and Beonux security guarantees (zero listening ports, read-only `EROFS` + `dm-verity` `/usr`, and post-quantum SSH defaults).

## Stability guarantees

`beonux-upgrade` follows `0.0.1` incremental SemVer (`0.0.999` → `0.1.0`). Breaking changes increment minor/major versions once `0.1.0+` is reached.

## License

Licensed under the [MIT License](LICENSE).
