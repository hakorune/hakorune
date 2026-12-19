"""Check that inventory reporting preserves the Cargo baseline gate contract."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import cargo_lib_red_baseline as baseline


class CargoLibRedBaselineTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(__file__).resolve().parents[4]
        self.path = self.root / baseline.DEFAULT_MANIFEST
        self.spec = baseline.load_manifest(self.path)
        self.inventory = baseline.read_receipt_lines(
            self.root / self.spec.inventory_path, allow_empty=False,
        )
        self.failures = baseline.read_receipt_lines(
            self.root / self.spec.failures_path, allow_empty=True,
        )

    def run_gate(self, observation, *, report):
        stdout, stderr = StringIO(), StringIO()
        with patch.object(baseline, "observe", return_value=observation) as observe:
            with redirect_stdout(stdout), redirect_stderr(stderr):
                status = baseline.run(self.root, self.path, report=report)
            observe.assert_called_once_with(self.root, self.spec)
        lines = stdout.getvalue().splitlines()
        reports = [
            json.loads(line.split(" REPORT ", 1)[1])
            for line in lines if " REPORT " in line
        ]
        return status, reports, stdout.getvalue(), stderr.getvalue()

    def test_report_with_unchanged_receipts_preserves_success(self):
        observation = baseline.Observation(
            self.spec.expected_summary, self.inventory, self.failures, self.spec.expected_exit_code,
        )
        status, reports, stdout, stderr = self.run_gate(observation, report=True)
        self.assertEqual((status, stderr), (0, ""))
        self.assertEqual(len(reports), 1)
        self.assertFalse(reports[0]["inventory"]["refresh_needed"])
        self.assertTrue(reports[0]["failures"]["names_match"])
        self.assertEqual(reports[0]["failures"]["known_red"], list(self.failures))
        old_status, old_reports, old_stdout, _ = self.run_gate(observation, report=False)
        self.assertEqual((old_status, old_reports), (0, []))
        self.assertEqual(stdout.splitlines()[1:], old_stdout.splitlines())

    def test_report_does_not_accept_renames_or_new_failures(self):
        old_name = next(name for name in self.inventory if name not in self.failures)
        new_name = f"moved::{old_name.rsplit('::', 1)[-1]}"
        inventory = tuple(sorted((set(self.inventory) - {old_name}) | {new_name}))
        failures = tuple(sorted(set(self.failures[1:]) | {new_name}))
        observation = baseline.Observation(
            self.spec.expected_summary, inventory, failures, self.spec.expected_exit_code,
        )
        status, reports, _, stderr = self.run_gate(observation, report=True)
        self.assertEqual(status, 1)
        self.assertIn("test inventory changed", stderr)
        self.assertEqual(reports[0]["inventory"]["added"], [new_name])
        self.assertEqual(reports[0]["inventory"]["removed"], [old_name])
        self.assertEqual(reports[0]["inventory"]["rename_candidates"], [
            {"before": old_name, "after": new_name},
        ])
        self.assertTrue(reports[0]["inventory"]["refresh_needed"])
        self.assertEqual(reports[0]["failures"]["new_red"], [new_name])
        self.assertEqual(reports[0]["failures"]["resolved_red"], [self.failures[0]])

    def test_abort_cannot_produce_a_complete_report(self):
        observation = baseline.Observation(
            self.spec.expected_summary, self.inventory, self.failures, -9,
        )
        status, reports, _, stderr = self.run_gate(observation, report=True)
        self.assertEqual((status, reports), (1, []))
        self.assertIn("invalid Cargo status and exit-code pair", stderr)

    def test_ambiguous_leaves_do_not_propose_a_rename(self):
        observation = baseline.Observation(
            baseline.CargoSummary("ok", 1, 0, 0, 0, 0), ("new::some_test",), (), 0,
        )
        report = baseline.observation_report(observation, ("a::some_test", "b::some_test"), ())
        self.assertEqual(report["inventory"]["rename_candidates"], [])
        self.assertEqual(report["inventory"]["removed"], ["a::some_test", "b::some_test"])


if __name__ == "__main__":
    unittest.main()
