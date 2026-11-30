#!/usr/bin/env python3
"""Report the owner of same-module array operation emission."""

from __future__ import annotations

import argparse
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()

    lines = [
        "output_contract=selected-method-array-slot-direct-op-owner-selection-v0",
        "input_contract=mir-array-slot-residence-selected-method-guard-surface-v0",
        "selected_owner=c_abi_same_module_instruction_emission",
        "implementation_owner_file=lang/c-abi/shims/hako_llvmc_ffi_same_module_body_emit.inc",
        "generic_array_residence_open=0",
        "winner_claim=0",
        "replacement_active=0",
        "hook_installed=0",
        "global_allocator=0",
        "summary=ok",
    ]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
