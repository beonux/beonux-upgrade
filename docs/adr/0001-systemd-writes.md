<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0001: systemd writes the update

- **Status:** Accepted
- **Date:** 2026-12-31, written down after the fact
- **Decided by:** Sebastien Rousseau

## Context

Writing a system to a disk is where an update program can do the most harm. systemd-sysupdate does it already, checks checksums and an OpenPGP signature, and is tested by many.

## Decision

We write no partition ourselves. beonux-upgrade decides what may be installed and what starts, and calls systemd for the rest.

## What follows

- The program is small, and has no crate of anybody else.
- Its answers depend on the words of systemd-sysupdate, such as when there is nothing new. Tests hold those words.
- The recovery system is one file, and that one we write ourselves: beside the old one, and renamed when it is whole.
