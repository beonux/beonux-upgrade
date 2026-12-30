# Operations Runbook: Beonux Atomic A/B Upgrade & Recovery Engine (`beonux-upgrade`)

## Purpose

This runbook defines deterministic verification, release readiness,
observability, and rollback procedures for `beonux/beonux-upgrade`.

## Local Verification Checklist

Run every verification gate from the repository root:

```bash
make lean
make test
make coverage
make bench
make sbom
make telemetry
```

## Telemetry and SBOM Contracts

### Telemetry (`beonux.telemetry.v1`)

`python3 scripts/observability.py` emits a deterministic JSON document
recording:

- `lean_theorems` and `lean_sorry_free`: count and soundness of Lean 4 proofs.
- `security_proofs`: confirmation that `Security.lean` is present and verified.
- `fuzz_targets`: number of ClusterFuzzLite targets under `fuzz/`.
- `workflows` and `workflows_sha_pinned`: strict 40-character SHA pinning audit.
- `reuse_present` and `licenses_dir`: REUSE 3.3 compliance status.
- `sbom_generator`, `architecture_doc`, `threat_model_doc`, `runbook_doc`:
  supply-chain and governance readiness flags.

### Deterministic SBOM (`SPDX-2.3`)

`python3 scripts/sbom.py` generates a byte-deterministic SPDX 2.3 JSON
bill of materials with SHA-256 digests for every tracked source file and
verifies double-run byte identity via `--verify`.

## Incident Response and Rollback

1. **Failed CI or Regression:** Halt merge on `feat/v0.0.1`, inspect failing
   gate logs, reproduce locally with `make test` / `make lean` / `make coverage`,
   and fix root cause before re-pushing signed commits.
2. **Supply-Chain Alert:** Rotate credentials if needed, audit workflow SHAs
   via `python3 scripts/observability.py`, regenerate and compare SPDX SBOM
   digests via `python3 scripts/sbom.py --verify`.
3. **Runtime / Boot Regression (OS Components):** Rely on automatic A/B
   rollback to the last known-good verified slot and inspect health telemetry.
