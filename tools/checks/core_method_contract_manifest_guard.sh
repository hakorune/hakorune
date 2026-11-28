#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="core-method-contract-manifest-guard"
source "$ROOT_DIR/tools/checks/lib/guard_common.sh"

guard_require_command "$TAG" python3
guard_require_files "$TAG" \
  "$ROOT_DIR/tools/core_method_contract_manifest_codegen.py" \
  "$ROOT_DIR/tools/checks/lib/core_method_contract_codegen_tests.py" \
  "$ROOT_DIR/lang/src/runtime/meta/core_method_contract_box.hako" \
  "$ROOT_DIR/lang/src/runtime/meta/generated/core_method_contract_manifest.json" \
  "$ROOT_DIR/src/mir/generated/core_method_contract_rows.rs" \
  "$ROOT_DIR/src/mir/resolved_semantics/core_method_instance_target.rs" \
  "$ROOT_DIR/src/mir/resolved_semantics/resolver_core_method_callable_contract.rs"

python3 "$ROOT_DIR/tools/checks/lib/core_method_contract_codegen_tests.py"
python3 "$ROOT_DIR/tools/core_method_contract_manifest_codegen.py" --check

guard_expect_fixed_in_file "$TAG" \
  "CoreMethodManifestBrandV2" \
  "$ROOT_DIR/src/mir/generated/core_method_contract_rows.rs" \
  "generated CoreMethod manifest brand is missing"
guard_expect_fixed_in_file "$TAG" \
  "CoreMethodInstanceTargetIssuerV1" \
  "$ROOT_DIR/src/mir/resolved_semantics/core_method_instance_target.rs" \
  "bounded CoreMethod/Home issuer is missing"
guard_expect_fixed_in_file "$TAG" \
  "ResolverCoreMethodCallableContractIssuerV1" \
  "$ROOT_DIR/src/mir/resolved_semantics/resolver_core_method_callable_contract.rs" \
  "resolver source/frame/target contract issuer is missing"

resolver_contract="$ROOT_DIR/src/mir/resolved_semantics/resolver_core_method_callable_contract.rs"
if rg -n 'only_loop_site|source_call_target|lookup_core_method_' "$resolver_contract"; then
  guard_fail "$TAG" \
    "resolver callable contract must not narrow Loop cardinality, reissue source relations, or lookup Core rows"
fi
resolver_contract_consumers="$({
  rg -l 'ResolverCoreMethodCallableContractIssuerV1::issue[[:alnum:]_]*' "$ROOT_DIR/src/mir" \
    --glob '*.rs' || true
} | sort -u)"
ordinary_source="$ROOT_DIR/src/mir/normal_callable_semantic_package/core_method_source/ordinary.rs"
core_source="$ROOT_DIR/src/mir/source_call_target/core_method.rs"
array_source="$ROOT_DIR/src/mir/source_call_target/named_array_method.rs"
while IFS= read -r path; do
  [[ -z "$path" ]] && continue
  case "$path" in
    "$ROOT_DIR/src/mir/resolved_semantics/callable_source_ledger_contract_tests.rs"|\
    "$ROOT_DIR/src/mir/resolved_semantics/core_method_instance_target_tests.rs"|\
    "$ROOT_DIR/src/mir/source_call_target/named_array_method_tests.rs"|\
    "$core_source"|"$array_source"|"$ordinary_source") ;;
    *) guard_fail "$TAG" "unexpected resolver callable-contract consumer: $path" ;;
  esac
done <<< "$resolver_contract_consumers"
guard_expect_fixed_in_file "$TAG" \
  "ResolverCoreMethodCallableContractIssuerV1::issue(" "$core_source" \
  "source-bound CoreMethod relation issuer is missing"
guard_expect_fixed_in_file "$TAG" \
  "ResolverCoreMethodCallableContractIssuerV1::issue_named_array(" "$array_source" \
  "named Array method source issuer is missing"
guard_expect_fixed_in_file "$TAG" \
  "ResolverCoreMethodCallableContractIssuerV1::issue_ordinary_source(" "$ordinary_source" \
  "ordinary method source issuer is missing"

core_lookup_consumers="$({
  rg -l 'lookup_core_method_result_row_v2' "$ROOT_DIR/src/mir" \
    --glob '*.rs' --glob '!core_method_result_kind.rs' || true
} | sort -u)"
if [[ -z "$core_lookup_consumers" ]]; then
  guard_fail "$TAG" "S0b callable-result Core lookup consumer is missing"
fi
while IFS= read -r path; do
  [[ -z "$path" ]] && continue
  case "$path" in
    "$ROOT_DIR/src/mir/callable_result_representation/call_proof.rs"|"$core_source"|"$array_source"|\
    "$ROOT_DIR/src/mir/resolved_semantics/home_map_local_store.rs"|\
    "$ROOT_DIR/src/mir/resolved_semantics/home_new_prefix_field_call.rs"|\
    "$ROOT_DIR/src/mir/resolved_semantics/named_array_append_only_source.rs"|\
    "$ROOT_DIR/src/mir/normal_callable_semantic_package/ordinary_new_borrowed_actual_method_result.rs"|\
    "$ROOT_DIR/src/mir/normal_callable_semantic_package/ordinary_new_borrowed_array_source.rs"|\
    "$ROOT_DIR/src/mir/normal_callable_semantic_package/ordinary_new_borrowed_formal_use_array_element.rs"|\
    "$ROOT_DIR/src/mir/normal_callable_semantic_package/ordinary_new_named_array_source_selection.rs") ;;
    *) guard_fail "$TAG" "unexpected Core result-kind lookup consumer: $path" ;;
  esac
done <<< "$core_lookup_consumers"

core_lookup_call_count="$({
  rg -o 'lookup_core_method_result_row_v2\(' \
    "$ROOT_DIR/src/mir/callable_result_representation" --glob '*.rs' \
      --glob '!**/tests/**' --glob '!*_tests.rs' || true
} | wc -l)"
if [[ "$core_lookup_call_count" -ne 1 ]]; then
  guard_fail "$TAG" \
    "expected exactly one disconnected callable-result Core lookup consumer, got $core_lookup_call_count"
fi

core_by_op_consumers="$({
  rg -l 'lookup_core_method_result_row_by_op_v2' "$ROOT_DIR/src/mir" \
    --glob '*.rs' --glob '!core_method_result_kind.rs' || true
} | sort -u)"
# The Dynamic recipe cosealer was retired. Keep by-op lookup private to the catalog file.
if [[ -n "$core_by_op_consumers" ]]; then
  guard_fail "$TAG" "unexpected by-op lookup consumer: $core_by_op_consumers"
fi

runtime_json_reads="$(
  rg -l 'core_method_contract_manifest\.json' "$ROOT_DIR/src" --glob '*.rs' || true
)"
while IFS= read -r path; do
  [[ -z "$path" ]] && continue
  case "$path" in
    "$ROOT_DIR/src/mir/core_method_op.rs"|"$ROOT_DIR/src/mir/core_method_result_kind.rs") ;;
    *) guard_fail "$TAG" "unexpected runtime manifest reader: $path" ;;
  esac
done <<< "$runtime_json_reads"
