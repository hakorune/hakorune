#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="mir-owner-count"
source "$ROOT_DIR/tools/checks/lib/guard_common.sh"
BASELINE="$ROOT_DIR/tools/checks/mir_owner_count_baseline.tsv"
guard_require_command "$TAG" cargo
guard_require_command "$TAG" python3
guard_require_command "$TAG" git
guard_require_files "$TAG" "$BASELINE"
# Share the existing parser crate and its dependencies. Keep one foreground
# Cargo, with the same four-job limit as the compiler's own build policy.
cd "$ROOT_DIR"
APPROVED_BASE="${1:-${MIR_OWNER_APPROVED_BASE:-$(git merge-base HEAD main)}}"
APPROVED_BASELINE="$(git show "$APPROVED_BASE:tools/checks/mir_owner_count_baseline.tsv")"
RETIRED="$ROOT_DIR/tools/checks/mir_owner_retired_symbols.txt"
guard_require_files "$TAG" "$RETIRED"
COUNTS="$(CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" cargo run --quiet --manifest-path "$ROOT_DIR/tools/checks/rust_source_topology/Cargo.toml" --bin mir_owner_census -- "$ROOT_DIR")"
python3 - "$BASELINE" "$COUNTS" "$APPROVED_BASELINE" "$RETIRED" "$ROOT_DIR/src" <<'PY'
import pathlib, sys
def parse_baseline(text):
    values = {}
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        key, value = line.split()
        if key in values or not value.isdecimal():
            raise SystemExit(f'[mir-owner-count] invalid or duplicate baseline row: {line}')
        values[key] = int(value)
    if not values:
        raise SystemExit('[mir-owner-count] empty baseline')
    return values
baseline = parse_baseline(pathlib.Path(sys.argv[1]).read_text())
approved = parse_baseline(sys.argv[3])
# N-2 introduced this metric at one. Older approved refs predate its row.
if "callee_result_kind_owners" not in approved:
    approved["callee_result_kind_owners"] = 1
# N-3 pins the new source-owner measurements at one on older approved refs.
for key in (
    "incoming_call_contract_owners",
    "forward_argument_origin_owners",
    "instance_actual_identity_payloads",
    "returned_field_actual_identity_owners",
    "object_actual_phase_owners",
):
    approved.setdefault(key, 1)
# DL-7 replaces the three shared Builder-branch writers with the CFG writer.
approved.setdefault("builder_branch_terminator_writers", 3)
approved.setdefault("static_incoming_source_entries", 2)
# N-4 merges the if and short-circuit entries into the existing function Binding SSA.
approved.setdefault("branch_binding_join_entries", 2)
approved.setdefault("function_binding_ssa_constructors", 2)
# G-1 introduced the RULES.md §8 shape ratchet at these counts.
for key, introduced in (("shape_len_literal_compares", 256), ("shape_len_matches", 3),
                        ("shape_exact_slice_patterns", 250), ("shape_nested_matches", 104)):
    approved.setdefault(key, introduced)
# DL-8 forbids compiler reexports of the shared runtime.
approved.setdefault("runtime_reexport_aliases", 0)
# STR-1 leaves one Rust owner for each text law.
for key in (
    "string_code_point_count_owners",
    "string_substring_clamp_owners",
    "string_forward_search_owners",
    "string_backward_search_owners",
):
    approved.setdefault(key, 1)
# MR-0 publishes one producer for each existing counted Box action.
approved.setdefault("counted_box_retain_writers", 1)
approved.setdefault("counted_box_release_writers", 1)
approved.setdefault("counted_map_placement_writers", 1)
approved.setdefault("checked_map_end_writers", 1)
if baseline.keys() != approved.keys():
    raise SystemExit('[mir-owner-count] approved metric keys differ')
for key, value in baseline.items():
    if value > approved[key]:
        raise SystemExit(f'[mir-owner-count] {key}: {approved[key]} -> {value}; 基準を上げるにはユーザーの決定が要る')
import re
retired = pathlib.Path(sys.argv[4]).read_text().splitlines()
retired = [name for name in retired if name and not name.startswith('#')]
if not retired or any(not re.fullmatch(r'[A-Za-z_][A-Za-z_0-9]*', name) for name in retired):
    raise SystemExit('[mir-owner-count] invalid or empty retired symbol list')
pattern = re.compile(r'\b(?:' + '|'.join(map(re.escape, retired)) + r')\b')
for source in pathlib.Path(sys.argv[5]).rglob('*'):
    if not source.is_file():
        continue
    match = pattern.search(source.read_text(errors='replace'))
    if match:
        raise SystemExit(f'[mir-owner-count] retired symbol {match[0]} remains in {source}')
actual = {}
for line in sys.argv[2].splitlines():
    key, value, pattern = line.split('\t', 2)
    if key in actual:
        raise SystemExit(f'[mir-owner-count] duplicate actual key: {key}')
    actual[key] = int(value)
    print(f'[mir-owner-count] {key}: {value} (baseline {baseline.get(key, "MISSING")}) — {pattern}')
if baseline.keys() != actual.keys():
    raise SystemExit(f'[mir-owner-count] metric keys differ: baseline-only={sorted(baseline.keys()-actual.keys())}, actual-only={sorted(actual.keys()-baseline.keys())}')
failed = False
for key, value in actual.items():
    if value > baseline[key]:
        print(f'[mir-owner-count] ERROR {key} increased: {baseline[key]} -> {value}; raising the baseline requires a user decision.', file=sys.stderr)
        failed = True
    elif value < baseline[key]:
        print(f'[mir-owner-count] ERROR {key} decreased: {baseline[key]} -> {value}; lower the baseline in this same change.', file=sys.stderr)
        failed = True
if failed:
    raise SystemExit(1)
print('[mir-owner-count] PASS: counts match the non-increasing baseline')
PY
