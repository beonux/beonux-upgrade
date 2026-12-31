<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Plan of beonux-upgrade

As of 31 December 2026, for version 0.0.1. Nothing is released yet.

## Done

| Step | What it is | Shown by |
| :--- | :--- | :--- |
| 1 | Look, install, try once, keep, go back | `make test`, and a virtual computer in beonux-core |
| 2 | The second signature | the same |
| 3 | A version that failed is remembered and not offered again | the same |
| 4 | The window for updates, in English and French | `tests/test_update_words.py` |
| 5 | `make install` under any prefix, `make uninstall`, two manual pages | `make verify-install` |
| 6 | A package for Arch Linux and a trial of a release | [release.yml](../.github/workflows/release.yml) |

## Left

| What | Why it is open |
| :--- | :--- |
| An update from one released version to the next | There is no release yet |
| The time back after a failed start | [Not measured](BENCHMARKS.md) |
| French in `beonux-upgrade` itself | `beonux-update` speaks it. The program below it is for scripts |
| A list that says how new it is | A server that is held back can hide an update. This needs a date in the signed list, and beonux-core writes that |

## What the owner decides

- The release. A signed tag makes a draft, and only the owner publishes it.
