#!/usr/bin/env python3
"""Project runtime storage names to the existing Rust, C and Python readers."""

import argparse
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
SOURCE = "crates/hakorune_runtime/src/config/storage_modes.toml"


def projections():
    settings = tomllib.loads((ROOT / SOURCE).read_text())
    names = {
        f"{family}_{kind}".upper(): value
        for family, modes in settings.items()
        for kind, value in modes.items()
    }
    if any(not re.fullmatch(r"[A-Za-z0-9_]+", value) for value in names.values()):
        raise ValueError("storage names must be ASCII identifiers")
    exact = (
        "TYPED_OBJECT_ENV", "TYPED_OBJECT_DIRECT_SLOT_EXACT",
        "ARRAY_SLOT_ENV", "ARRAY_SLOT_DIRECT_ARRAY_I64_EXACT",
    )
    heading = f"Generated from {SOURCE} by tools/storage_modes_codegen.py."
    yield ("crates/hakorune_runtime/src/config/storage_mode_names.rs",
           [f"// {heading}", *[f"pub const {key}: &str = {json.dumps(value)};"
                               for key, value in names.items()]])
    yield ("lang/c-abi/shims/hako_storage_mode_names.inc",
           [f"/* {heading} */", *[f"#define HAKO_STORAGE_{key} {json.dumps(names[key])}"
                                  for key in exact]])
    yield ("src/llvm_py/instructions/storage_mode_names.py",
           [f"# {heading}", *[f"{key} = {json.dumps(names[key])}" for key in exact]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for relative, lines in projections():
        output = ROOT / relative
        text = "\n".join(lines) + "\n"
        if not args.check:
            output.write_text(text)
        elif not output.is_file() or output.read_text() != text:
            raise SystemExit(f"[storage-mode-names/drift] run tools/storage_modes_codegen.py for {relative}")


if __name__ == "__main__":
    main()
