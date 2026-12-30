# Threat Model: Beonux Atomic A/B Upgrade & Recovery Engine (`beonux-upgrade`)

## Scope and Trust Boundaries

This document defines the STRIDE threat model for `beonux/beonux-upgrade`.
Primary security risks in scope: Corrupted UKI write, downgrade attack, partial recovery flash, and unverified `SHA256SUMS` manifest injection.

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    EXT["<b>Input not trusted</b><br/>Files and downloads"]:::ingress
    READ["<b>Strict reading</b><br/>Refuses the unknown"]:::security
    CORE["<b>beonux-upgrade</b><br/>Rules proven in Lean 4"]:::control
    CI["<b>CI</b><br/>Actions pinned to a commit"]:::control
    OUT["<b>Result</b><br/>Checked files and a report"]:::storage
    EXT --> READ
    READ --> CORE
    CORE --> OUT
    CI -.-> OUT
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. Where trust begins - input is read strictly before beonux-upgrade uses
it, and CI checks the result.

**Legend:** blue is what is not trusted, green is a check, amber is what does
the work, grey is what is kept. A solid line is the way of the data, a dotted
line is a check from outside.

**Terms & units:** CI: continuous integration, the checks GitHub runs. Lean 4: a
language in which a proof is checked by a program. Pinned: fixed to one exact
version by its commit.

## STRIDE Analysis and Control Traceability

| Category | Threat Scenario | Mitigation Control | Verification Evidence |
| :--- | :--- | :--- | :--- |
| **Spoofing** | Forged upstream commits, tags, or CI actions | 40-char SHA-pinned workflows, GPG-signed commits (`-s -S`), explicit `permissions` | `scripts/observability.py`, `Security.lean` (`supply_chain_pinned_requires_40_hex`) |
| **Tampering** | Corrupted artifacts, path traversal, or silent drift | SHA-256 verification, two signatures on the list of an update (OpenPGP and ML-DSA-87), SPDX 2.3 SBOM, REUSE 3.3 metadata, strict relative path validation | `scripts/sbom.py`, `Security.lean` (`path_traversal_rejected`, `digest_binding_injective`) |
| **Repudiation** | Unattributed changes or unverifiable build state | Signed git history, deterministic `beonux.telemetry.v1` JSON snapshots | `make telemetry`, `git log --show-signature` |
| **Information Disclosure** | Secret leaks, unintended network exposure, active SVG/XSS | Zero listening ports, least-privilege workflow tokens, inert asset validation | `Security.lean` (`zero_listening_ports_enforced`), CodeQL |
| **Denial of Service** | Malformed inputs crashing parsers or exhausting resources | Bounded parsing, ClusterFuzzLite continuous fuzzing, benchmark regression suites | `fuzz/`, `.github/workflows/cflite-*.yml`, `make bench` |
| **Elevation of Privilege** | Unsafe shell expansion, unsafe memory, or broken rollback | `shellcheck` 0 warnings, `#![forbid(unsafe_code)]` (Rust), atomic A/B rollback | `Security.lean` (`rollback_preserves_verified_slot`), `make test` |

## Vulnerability Disclosure

Security vulnerabilities MUST be reported privately via GitHub Private
Vulnerability Reporting as documented in [SECURITY.md](../SECURITY.md).
