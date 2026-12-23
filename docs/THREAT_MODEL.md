# Threat Model: Beonux Atomic A/B Upgrade & Recovery Engine (`beonux-upgrade`)

## Scope and Trust Boundaries

This document defines the STRIDE threat model for `beonux/beonux-upgrade`.
Primary security risks in scope: Corrupted UKI write, downgrade attack, partial recovery flash, and unverified `SHA256SUMS` manifest injection.

```mermaid
flowchart LR
    EXT["Untrusted Inputs / External Artifacts"] -->|"Strict Parser + Fuzzing"| CORE["beonux-upgrade Core Logic"]
    CORE -->|"Lean 4 Verified Invariants"| OUT["Verified Artifacts & Telemetry"]
    CI["GitHub Actions (40-char SHA Pinned)"] -->|"CodeQL + Scorecard + SBOM"| OUT
```

## STRIDE Analysis and Control Traceability

| Category | Threat Scenario | Mitigation Control | Verification Evidence |
| :--- | :--- | :--- | :--- |
| **Spoofing** | Forged upstream commits, tags, or CI actions | 40-char SHA-pinned workflows, GPG-signed commits (`-s -S`), explicit `permissions` | `scripts/observability.py`, `Security.lean` (`supply_chain_pinned_requires_40_hex`) |
| **Tampering** | Corrupted artifacts, path traversal, or silent drift | SHA-256 verification, SPDX 2.3 SBOM, REUSE 3.3 metadata, strict relative path validation | `scripts/sbom.py`, `Security.lean` (`path_traversal_rejected`, `digest_binding_injective`) |
| **Repudiation** | Unattributed changes or unverifiable build state | Signed git history, deterministic `beonux.telemetry.v1` JSON snapshots | `make telemetry`, `git log --show-signature` |
| **Information Disclosure** | Secret leaks, unintended network exposure, active SVG/XSS | Zero listening ports, least-privilege workflow tokens, inert asset validation | `Security.lean` (`zero_listening_ports_enforced`), CodeQL |
| **Denial of Service** | Malformed inputs crashing parsers or exhausting resources | Bounded parsing, ClusterFuzzLite continuous fuzzing, benchmark regression suites | `fuzz/`, `.github/workflows/cflite-*.yml`, `make bench` |
| **Elevation of Privilege** | Unsafe shell expansion, unsafe memory, or broken rollback | `shellcheck` 0 warnings, `#![forbid(unsafe_code)]` (Rust), atomic A/B rollback | `Security.lean` (`rollback_preserves_verified_slot`), `make test` |

## Vulnerability Disclosure

Security vulnerabilities MUST be reported privately via GitHub Private
Vulnerability Reporting as documented in [SECURITY.md](../SECURITY.md).
