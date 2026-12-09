#!/usr/bin/env python3
"""Emit Rust parser observations alongside the Language v1 contract fixtures."""

from __future__ import annotations

import argparse
import json
import pathlib

from grammar_contract_corpus import fixtures_by_id
from rust_parser_adapter import observe_rust_fixture


ROOT = pathlib.Path(__file__).resolve().parents[2]
PROBE_FIXTURE_IDS = (
    "guard_expr_else_canonical",
    "try_statement_canonical_reject",
    "match_canonical",
    "from_super_call_canonical_reject",
)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=pathlib.Path, default=ROOT / "target/debug/hakorune")
    parser.add_argument("--output", type=pathlib.Path)
    args = parser.parse_args()
    if not args.bin.is_file():
        raise SystemExit(f"grammar contract report requires binary: {args.bin}")

    fixtures = fixtures_by_id()
    report = []
    for fixture_id in PROBE_FIXTURE_IDS:
        fixture = fixtures[fixture_id]
        report.append(
            {
                "fixture_id": fixture_id,
                "row_id": fixture["row_id"],
                "profile": fixture["profile"],
                "expected": {
                    "accepted": fixture["accepted"],
                    "normalized_form": fixture["normalized_form"],
                    "stable_reject_tag": fixture["stable_reject_tag"],
                },
                "rust": observe_rust_fixture(args.bin, fixture),
            }
        )
    payload = json.dumps(
        {
            "schema": "language-v1-grammar-drift-v0",
            "probes": report,
        },
        indent=2,
    )
    if args.output:
        args.output.write_text(payload + "\n", encoding="utf-8")
    else:
        print(payload)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
