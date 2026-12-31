<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# What beonux-upgrade takes from others, and why

`make check` compares the tables with a version with the files of the repository: a new dependency without a reason fails, and so does a line about one that is gone. A new one also needs the owner's yes, by name.

## In the program

| Name | Version | Why |
| :--- | :--- | :--- |
| `beonux-decisions` | by commit | Our own rules for going back and for keeping a version, with their proofs |

There is no crate of anybody else. SHA-256 is our own code, tested with the examples of the standard.

## On the computer

| What | Needed for |
| :--- | :--- |
| systemd (`systemd-sysupdate`, `bootctl`, `systemd-bless-boot`) | fetching and writing a version, and choosing which one starts |
| gnupg (`gpgv`) | checking the first signature on the list of parts |
| openssl | checking the second signature |
| curl | fetching the list and its signature |
| iproute2 (`ss`) | looking for programs that listen on the network |
| Bash, Python 3 | `beonux-update`; Python reads the answer of `bootctl` |
| sudo | asking for the password of an administrator |

## For tests

| Name | Version | Why |
| :--- | :--- | :--- |
| `libfuzzer-sys` | 0.4 | Gives strange input to seven readers |
| `gcr.io/oss-fuzz-base/base-builder-rust` | by digest | Builds the fuzz targets for ClusterFuzzLite |
| `google/clusterfuzzlite` | by commit | Runs the fuzz targets on each pull request |
| `cargo-deny` | 0.20.2 | Stops a crate with a known fault or another licence |
| `rust-code-analysis-cli` | 0.0.25 | Measures how hard a function is to read |
| `ubuntu` | 26.04, by digest | The development container |
| `archlinux` | by digest | A trial of the package, in CI only |

`ruff`, in `.github/ruff.txt` with its checksum, checks our Python in CI.

`reuse` 6.3.0 with `chardet` 7.8.0 looks in CI that every file names its licence. Both, and what they need, are in `.github/reuse.txt` with their checksums.

## For CI and releases

| Name | Version | Why |
| :--- | :--- | :--- |
| `actions/checkout` | by commit | Fetches the source |
| `actions/upload-artifact` | by commit | Keeps the files of a release with the run |
| `actions/download-artifact` | by commit | Hands them to the next job |
| `actions/attest-build-provenance` | by commit | Signs who built the files of a release |
| `dtolnay/rust-toolchain` | by commit | Installs the current stable Rust |
| `github/codeql-action` | by commit | Looks for weaknesses, and takes the reports of the other scanners |
| `ossf/scorecard-action` | by commit | Measures how this repository is kept |
