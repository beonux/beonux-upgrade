# Architecture: Beonux Atomic A/B Upgrade & Recovery Engine (`beonux-upgrade`)

## Overview

`beonux/beonux-upgrade` provides the Rust A/B update engine, SHA-256 manifest verifier, health checker, and atomic recovery partition updater.
Every build, test, formal proof, and supply-chain verification step executes
deterministically with zero unapproved third-party dependencies.

## System Boundaries

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    SRC["<b>Sources</b><br/>Code and configuration"]:::ingress
    TEST["<b>Tests and fuzzing</b><br/>tests/ and fuzz/"]:::security
    LEAN["<b>Proofs and contents list</b><br/>proofs/ and the SBOM"]:::security
    REPORT["<b>Report</b><br/>beonux.telemetry.v1 JSON"]:::storage
    CI["<b>CI</b><br/>Pinned actions and CodeQL"]:::control
    SRC --> TEST
    SRC --> LEAN
    TEST --> REPORT
    LEAN --> REPORT
    REPORT --> CI
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. What checks a change - tests, fuzzing, Lean proofs and the list of
contents each report their result, and CI runs them for every change.

**Legend:** blue is what goes in, green is a check, grey is what is kept, amber
is what runs the checks. A solid line shows the order.

**Terms & units:** CI: continuous integration, the checks GitHub runs. CodeQL:
GitHub's code scanner. Fuzzing: running code on made-up input to find faults.
JSON: a text format for data. Lean 4: a language in which a proof is checked by
a program. SBOM: software bill of materials, the list of contents. SHA-256: a
fingerprint of 256 bits.

## Core Components

- **Domain Boundary:** EFI System Partition (`/efi`), A/B UKI boot slots, recovery staging directory, and `systemd-sysupdate` CLI boundary.
- **Formal Specification (`proofs/BeonuxUpgradeProofs`):** Lean 4.37.1 proofs
  verifying version monotonicity, 6-locale i18n totality, domain invariants,
  and formal security properties (`Security.lean`) with zero `sorry`/`admit`/`axiom`.
- **Decisions (`beonux-decisions`):** Which copy a rollback starts is decided by
  `is_fallback`, and whether a new system may be kept by `has_passed_trial`, both in
  [beonux-decisions](https://github.com/beonux/beonux-decisions), pinned by commit. It is our own
  crate and the only dependency.
- **Trial (`src/trial.rs`):** `beonux-upgrade health` looks once a second for up to a minute and
  asks `has_passed_trial` each time. It recognises a restarted login screen by the ID systemd
  gives each start of greetd, which exits when its login screen does.
- **Fuzzing (`fuzz/`):** ClusterFuzzLite targets with deterministic seed corpora
  for continuous PR and batch fuzzing.
- **Localization (`scripts/i18n_catalog.py` or `src/i18n.rs`):** Zero-dependency
  6-locale catalog (`en-GB` default, `en-US`, `fr-FR`, `de-DE`, `es-ES`, `ja-JP`)
  with verified placeholder parity.
- **Supply Chain & Observability (`scripts/sbom.py`, `scripts/observability.py`):**
  Deterministic SPDX 2.3 JSON SBOM generation, REUSE 3.3 licensing metadata, and
  structured `beonux.telemetry.v1` JSON output.

## Key Engineering Invariants

1. **Hermetic & Reproducible:** Repeated builds and SBOM generations produce
   byte-identical outputs.
2. **Fail Safe:** Every state transition validates inputs and digests before
   mutating persistent state.
3. **Zero Listening Ports:** No runtime component opens an unauthenticated
   network listener.
4. **100% Verification Discipline:** Automated tests, formal proofs, fuzzing,
   linting, and benchmarks run as blocking CI gates.
