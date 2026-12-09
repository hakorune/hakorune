#!/usr/bin/env python3
"""Focused tests for the smoke-owner-pack argv contract."""

from __future__ import annotations

import copy
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from manifest_runner import validate_row_kind_contract


BASE_ENTRY = {
    "id": "owner-pack",
    "row_kind": "smoke-owner-pack",
    "cmd": [
        "bash",
        "tools/smokes/v2/run.sh",
        "--profile",
        "quick",
        "--owner-profile",
        "integration",
        "--suite",
        "real-apps-exe-boundary",
        "--dry-run",
        "--skip-preflight",
    ],
}

class ManifestRunnerOwnerPackTest(unittest.TestCase):
    def test_exact_runner_contract_is_accepted(self) -> None:
        validate_row_kind_contract(copy.deepcopy(BASE_ENTRY), "test")

    def test_missing_suite_is_rejected(self) -> None:
        entry = copy.deepcopy(BASE_ENTRY)
        suite_index = entry["cmd"].index("--suite")
        del entry["cmd"][suite_index : suite_index + 2]
        with self.assertRaises(SystemExit):
            validate_row_kind_contract(entry, "test")

    def test_filter_is_rejected(self) -> None:
        entry = copy.deepcopy(BASE_ENTRY)
        entry["cmd"].extend(["--filter", "phase2050"])
        with self.assertRaises(SystemExit):
            validate_row_kind_contract(entry, "test")

    def test_non_runner_command_is_rejected(self) -> None:
        entry = copy.deepcopy(BASE_ENTRY)
        entry["cmd"][1] = "tools/smokes/v2/run_other.sh"
        with self.assertRaises(SystemExit):
            validate_row_kind_contract(entry, "test")


if __name__ == "__main__":
    unittest.main()
