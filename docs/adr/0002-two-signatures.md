<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0002: Two signatures by two methods

- **Status:** Accepted
- **Date:** 2026-12-31, written down after the fact
- **Decided by:** Sebastien Rousseau

## Context

systemd-sysupdate checks an OpenPGP signature. A quantum computer may forge such a one some day, and computers that are sold now will still be in use then.

## Decision

The list of an update has a second signature with ML-DSA-87 (FIPS 204), which openssl checks before systemd is called.

## What follows

- Both have to be right. A fault in one method is not enough to install a system.
- An image without the second key installs nothing. Every image has it, also one for development.
- The status 3 means a wrong signature and 4 one that did not arrive, so that a person is not frightened by a slow network.
