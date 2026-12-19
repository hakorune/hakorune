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
# AB-1 broadened the placement census to cover Map and Array together.
# Keep the approved limit when comparing with the pre-migration Map key.
if "counted_container_placement_writers" not in approved:
    approved["counted_container_placement_writers"] = approved.pop("counted_map_placement_writers", 1)
approved.setdefault("checked_map_end_writers", 1)
# MR-2 keeps indexed and counted slot transfers in one Append emitter.
approved.setdefault("owned_array_append_writers", 1)
# MR-3a keeps the checked counted-Map install in one emitter.
approved.setdefault("counted_map_install_writers", 1)
approved.setdefault("map_install_value_writers", 2)
approved.setdefault("map_outcome_end_writers", 3)
# DL-10 binds authored storage names and the two existing plugin policy functions.
approved.setdefault("storage_mode_name_owners", 6)
approved.setdefault("plugin_fallback_policy_owners", 2)
# JS-1 retired the Recipe closure and left Resolve as the loop value join owner.
approved.setdefault("loop_value_join_owners", 2)
# Text and Dynamic carrier proofs share Resolve normal-edge selection.
approved.setdefault("ordinary_branch_carrier_join_owners", 1)
approved.setdefault("dynamic_materialize_borrowed_writers", 1)
# ST-1 reads the existing Dynamic loan when preparing an expression.
approved.setdefault("expression_dynamic_argument_loan_issuers", 2)
# ST-2 delegates the original static forwarding decision to one projection.
approved.setdefault("static_argument_transport_owners", 2)
# ST-3 uses a shared original-actual preparation entry for if and Loop conditions.
approved.setdefault("conditional_argument_preparation_owners", 1)
# ST-4 reads the original Dynamic argument through the common reaching-value owner.
approved.setdefault("dynamic_argument_read_owners", 1)
approved.setdefault("dynamic_local_reaching_read_owners", 2)
# ST-5 shares one source lifecycle issuer for carrier replacements.
approved.setdefault("loop_carrier_transition_owners", 1)
# ST-9 keeps checked Entry ownership on the existing source Header basis.
approved.setdefault("loop_entry_carrier_basis_owners", 1)
# ST-6 uses the normal-result rule to decide when the source SUM needs the RHS.
approved.setdefault("source_binary_rhs_domain_owners", 1)
# DL-13 shares the original argument lookup and the primary Phi check.
approved.setdefault("source_loop_original_call_lookups", 9)
approved.setdefault("builder_loop_point_phi_lookups", 4)
# DL-15 routes repeated package reads through their existing owners.
approved.setdefault("borrowed_ingress_inline_reads", 103)
approved.setdefault("call_argument_plan_inline_patterns", 45)
approved.setdefault("incoming_site_inline_filters", 39)
# DL-16 replaces the borrowed-formal alias fixed point with Resolve R2.
approved.setdefault("borrowed_alias_trace_owners", 2)
# ST-7 extends the existing completed carrier result owner.
approved.setdefault("qualified_carrier_return_owners", 1)
# UN-1 retires the separate original formal source projection.
approved.setdefault("original_formal_source_union_owners", 2)
approved.setdefault("original_argument_source_selectors", 2)
approved.setdefault("borrowed_materialization_duplicate_owners", 3)
approved.setdefault("dynamic_carrier_receiver_owners", 1)
approved.setdefault("active_expression_reference_owners", 1)
# DL-17a pins these owner counts at their measured pre-cleanup levels.
approved.setdefault("borrowed_formal_ingress_issue_writers", 81)
approved.setdefault("map_read_fact_writers", 10)
approved.setdefault("retained_local_emission_progress_owners", 3)
approved.setdefault("source_loop_branch_phi_writers", 3)
# DL-17b seals the static actual and shares leaf and branch snapshot owners.
approved.setdefault("static_actual_policy_owners", 5)
approved.setdefault("original_expression_copy_writers", 2)
approved.setdefault("if_arm_snapshot_reads", 9)
approved.setdefault("loop_carrier_snapshot_scans", 3)
# DL-17c interprets four Map read contracts in one source walker.
approved.setdefault("map_read_chain_walkers", 4)
# DL-17d-g replaces the four receiver provenance decisions with the SUM.
approved.setdefault("lexical_receiver_class_owners", 4)
# DL-17e-b shares the original receiver acquisition between result queries.
approved.setdefault("receiver_result_acquisition_owners", 1)
approved.setdefault("exact_original_call_identity_owners", 1)
# Keep the source qualification and the independent witness comparisons.
approved.setdefault("original_object_return_call_site_key_checks", 4)
approved.setdefault("original_call_sum_projection_owners", 1)
# ST-15 shares the condition producer census for borrowed Phis.
approved.setdefault("condition_borrowed_phi_classifiers", 1)
# ST-16 also removes the constructor's copy of the argument schedule.
approved.setdefault("computed_argument_normal_order_assemblers", 3)
# ST-17 retains a single issuer for lexical Dynamic aliases and writes.
approved.setdefault("dynamic_alias_support_issuers", 1)
approved.setdefault("dynamic_rebind_home_writers", 1)
# XR-4c retires the nearest-statement, parent and literal-rescan lookups.
approved.setdefault("comparison_refusal_pickers", 3)
# GR-1 registers structure rows at their measured values. They may only go down:
# a decrease passes with a notice, and that change lowers the baseline with it.
DOWN_ONLY = {
    "ordinary_new_claim_ledger_fields": 60,
    "ordinary_new_claim_ledger_methods": 835,
    "ordinary_new_claim_ledger_writer_files": 161,
    "src_largest_dependency_cycle_files": 1166,
    "resolve_instruction_constructor_files": 15,
    "lowering_entries_expression": 1,
    "lowering_entries_call": 5,
    "lowering_entries_if": 2,
    "lowering_entries_loop": 1,
}
for key, introduced in DOWN_ONLY.items():
    approved.setdefault(key, introduced)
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
root = pathlib.Path(sys.argv[5]).parent
runtime = root / "crates/hakorune_runtime/src"
kernel = root / "crates/nyash_kernel/src"
rust_paths = [path for directory in (root / "src", runtime, kernel)
              for path in directory.rglob("*.rs")]
policy_definition = re.compile(
    r"\bfn\s+(?:vm_compat_fallback_allowed|plugin_compat_fallback_enabled)\s*\("
)
storage_read = re.compile(
    r'(?:\b(?:var|var_os|env_string|getenv|environ\.get)\(\s*|'
    r'\bconst\s+\w+\s*:\s*&str\s*=\s*)"HAKO_(?:TYPED_OBJECT|ARRAY_SLOT)_STORE"'
)
c_paths = (root / "lang/c-abi/shims").rglob("*.inc")
python_paths = (root / "src/llvm_py/instructions").rglob("*.py")
modes = re.compile(r'(?m)^env\s*=\s*"HAKO_(?:TYPED_OBJECT|ARRAY_SLOT)_STORE"')
table_owners = sum(bool(modes.search(path.read_text())) for path in (runtime / "config").rglob("*.toml"))
projection = runtime / "config/storage_mode_names.rs"
literal_owners = sum(
    bool(storage_read.search(path.read_text()))
    for path in (*rust_paths, *c_paths, *python_paths) if path != projection
)
actual["storage_mode_name_owners"] = table_owners + literal_owners
actual["plugin_fallback_policy_owners"] = sum(
    len(policy_definition.findall(path.read_text())) for path in rust_paths
)
sys.path.insert(0, str(root / "tools/checks/lib"))
from src_file_dependency_scc import measure
actual["src_largest_dependency_cycle_files"] = measure(root)["largest"]
for key in ("storage_mode_name_owners", "plugin_fallback_policy_owners", "src_largest_dependency_cycle_files"):
    print(f"[mir-owner-count] {key}: {actual[key]} (baseline {baseline.get(key, 'MISSING')})")
if baseline.keys() != actual.keys():
    raise SystemExit(f'[mir-owner-count] metric keys differ: baseline-only={sorted(baseline.keys()-actual.keys())}, actual-only={sorted(actual.keys()-baseline.keys())}')
failed = False
for key, value in actual.items():
    if value > baseline[key]:
        print(f'[mir-owner-count] ERROR {key} increased: {baseline[key]} -> {value}; raising the baseline requires a user decision.', file=sys.stderr)
        failed = True
    elif value < baseline[key] and key in DOWN_ONLY:
        print(f'[mir-owner-count] NOTICE {key} decreased: {baseline[key]} -> {value}; 基準を下げてください (lower the baseline in the commit that reduced it).', file=sys.stderr)
    elif value < baseline[key]:
        print(f'[mir-owner-count] ERROR {key} decreased: {baseline[key]} -> {value}; lower the baseline in this same change.', file=sys.stderr)
        failed = True
if failed:
    raise SystemExit(1)
print('[mir-owner-count] PASS: counts match the non-increasing baseline')
PY
