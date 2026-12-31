<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0003: The rules are in a crate of their own

- **Status:** Accepted
- **Date:** 2026-12-31, written down after the fact
- **Decided by:** Sebastien Rousseau

## Context

Which version to go back to, and whether a new one may stay, are short rules with bad results when they are wrong. The Mac app needs the same ones.

## Decision

They are in `beonux-decisions`, where they are proved, and are pinned here by commit.

## What follows

- The proofs are about the rules. What reads the disk and hands the facts to them is here, and is tested.
- A change of a rule is a change in two repositories.
