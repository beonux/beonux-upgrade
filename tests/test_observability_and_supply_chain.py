#!/usr/bin/env python3
"""Unit & automation tests for telemetry observability, Scorecard, REUSE, and multi-fuzzer hygiene."""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import observability  # noqa: E402


class TestObservabilityAndSupplyChain(unittest.TestCase):
    """Verify structured JSON observability, OpenSSF Scorecard, REUSE, and multi-target fuzzing."""

    def test_telemetry_snapshot_and_json_roundtrip(self):
        """Verify telemetry snapshot reports healthy Lean, fuzz, Scorecard, CodeQL & REUSE state."""
        snap = observability.collect_telemetry(ROOT)
        self.assertEqual(snap["schema"], observability.SCHEMA_VERSION)
        self.assertEqual(snap["organization"], "beonux")
        self.assertGreaterEqual(int(snap["lean_theorems"]), 8)
        self.assertTrue(snap["lean_sorry_free"])
        self.assertGreaterEqual(int(snap["fuzz_targets"]), 2)
        self.assertTrue(snap["workflows_sha_pinned"])
        self.assertTrue(snap["reuse_present"])
        self.assertTrue(snap["scorecard_workflow"])
        self.assertTrue(snap["codeql_workflow"])
        self.assertTrue(snap["lean_workflow"])

        raw = json.dumps(snap)
        parsed = observability.parse_telemetry_json(raw)
        self.assertEqual(parsed["repository"], snap["repository"])
        with self.assertRaises(ValueError):
            observability.parse_telemetry_json('{"schema":"bad"}')

    def test_observability_cli_and_fuzz_target_replay(self):
        """Verify CLI entry point succeeds and replays observability fuzz seeds if present."""
        self.assertEqual(observability.main(["--compact"]), 0)
        fuzz_file = ROOT / "fuzz/fuzz_observability_and_config.py"
        if fuzz_file.is_file():
            sys.path.insert(0, str(ROOT / "fuzz"))
            import fuzz_observability_and_config  # noqa: PLC0415

            for seed in sorted((ROOT / "fuzz/corpus/observability_and_config").iterdir()):
                fuzz_observability_and_config.check(seed.read_bytes())


if __name__ == "__main__":
    unittest.main()
