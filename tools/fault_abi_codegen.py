#!/usr/bin/env python3
"""Generate Rust and C projections of the runtime Fault ABI manifest."""

import argparse
from pathlib import Path
import re
import tomllib

from extern_call_route_descriptor_codegen import write_or_check

ROOT = Path(__file__).resolve().parents[1]
SPEC = "spec/runtime/fault_abi_v1.toml"
RUST_OUT = ROOT / "crates/hakorune_runtime/src/abi/fault_abi_v1.rs"
C_OUT = ROOT / "include/nyrt_fault_abi_values_v1.h"
GROUPS = {
    "fault_reasons": ("FAULT_REASON", "u32", "u"),
    "process_result_kinds": ("PROCESS_RESULT", "i64", "u"),
    "dynamic_tags": ("DYNAMIC_TAG", "u32", "u"),
    "dynamic_invocation_operands": ("DYNAMIC_INVOCATION", "u32", "u"),
    "string_operands": ("STRING", "u32", "u"),
    "array_owned_profiles": ("ARRAY_OWNED_PROFILE", "u32", "u"),
    "status": ("FAULT", "u32", ""),
    "process": ("PROCESS", "i32", ""),
}


def load_manifest() -> tuple[list[list[tuple[str, int, str, str]]], dict[str, str]]:
    with (ROOT / SPEC).open("rb") as source:
        manifest = tomllib.load(source)
    residence = manifest.pop("map_counted_residence", None)
    formats = {
        "INSTALL_SYMBOL": r"nyash\.[a-z0-9_.]+",
        "READ_SYMBOL": r"nyash\.[a-z0-9_.]+",
        "ARCHIVE_SECTION": r"\.nyash\.[a-z0-9_.]+",
        "INSTALL_OPERATION": r"map_[a-z0-9_]+",
        "READ_OPERATION": r"map_[a-z0-9_]+",
    }
    if (not isinstance(residence, dict) or residence.keys() != formats.keys()
            or any(not isinstance(value, str) or not re.fullmatch(formats[field], value)
                   for field, value in residence.items())):
        raise SystemExit(f"{SPEC}: invalid Map counted residence capability")
    if manifest.pop("schema_version", None) != 1 or manifest.keys() != GROUPS.keys():
        raise SystemExit(f"{SPEC}: invalid Fault ABI schema")
    groups = []
    for group, (prefix, rust_type, c_suffix) in GROUPS.items():
        values = manifest[group]
        if not isinstance(values, dict) or not values:
            raise SystemExit(f"{SPEC}: invalid group {group}")
        entries = []
        seen = set()
        ceiling = 255 if group == "process" else 2**32 - 1
        for name, value in values.items():
            if (not re.fullmatch(r"[A-Z][A-Z0-9_]*", name)
                    or type(value) is not int or not 0 <= value <= ceiling or value in seen):
                raise SystemExit(f"{SPEC}: invalid or duplicate value in {group}.{name}")
            seen.add(value)
            entries.append((f"NYRT_{prefix}_{name}_V1", value, rust_type, c_suffix))
        groups.append(entries)
    return groups, residence


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    groups, residence = load_manifest()
    notice = f"Generated from {SPEC} by tools/fault_abi_codegen.py."
    rust = "\n\n".join("\n".join(f"pub const {name}: {ty} = {value};"
                                 for name, value, ty, _ in group) for group in groups)
    # Keep the existing C status enumerators (including in C++). Their
    # decimal macro values can also be spelled inside generated LLVM text.
    c = "\n\n".join(
        "\n".join(
            f"#define {name.removesuffix('_V1') + '_VALUE_V1' if key == 'status' else name} {value}{suffix}"
            for name, value, _, suffix in group
        )
        for key, group in zip(GROUPS, groups)
    )
    for field, value in residence.items():
        name = f"NYRT_MAP_COUNTED_{field}_V1"
        if field.endswith("_OPERATION"):
            rust += f'\npub const {name}: &str = "{value}";'
        else:
            macro = name.lower()
            rust += (f'\n\n#[macro_export]\nmacro_rules! {macro} {{\n'
                     f'    () => {{ "{value}" }};\n}}\n'
                     f'pub const {name}: &str = {macro}!();')
        c += f'\n#define {name} "{value}"'
    outputs = {
        RUST_OUT: f"//! {notice}\n\n{rust}\n",
        C_OUT: (f"/* {notice} */\n"
                "#ifndef NYRT_FAULT_ABI_VALUES_V1_H\n#define NYRT_FAULT_ABI_VALUES_V1_H\n\n"
                f"{c}\n\n#endif\n"),
    }
    changed = [write_or_check(path, contents, args.check) for path, contents in outputs.items()]
    return int(args.check and any(changed))


if __name__ == "__main__":
    raise SystemExit(main())
