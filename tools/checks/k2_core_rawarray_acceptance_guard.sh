#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"
source "$ROOT_DIR/tools/checks/lib/llvmlite_python.sh"

KERNEL_TESTS=(
  runtime_data_invalid_handle_returns_zero
  runtime_data_array_round_trip_keeps_rawarray_contract
  runtime_data_array_has_keeps_route_fail_safe_contract
  runtime_data_array_non_i64_keys_keep_fail_safe_fallback_contract
  runtime_data_scalar_handle_keeps_route_only_contract
  array_set_h_compat_return_code_contract
  array_runtime_data_route_hi_contract_roundtrip
  array_runtime_data_route_hii_contract_roundtrip
  array_runtime_data_route_hh_contract_roundtrip
  runtime_v0_slice_invalid_handle_contract
  array_get_hi_bool_returns_i64_contract
  primitive_append_callers_return_committed_lengths_and_preserve_types
  rawarray_aliases_reject_invalid_index_and_handle
  rawarray_reserve_and_grow_preserve_length_and_value
)

LANE_TESTS=(
  slot_store_bool_births_inline_bool_lane
  slot_store_box_preserves_inline_bool_lane_for_bool_values
  slot_store_f64_births_inline_f64_lane
  slot_store_box_preserves_inline_f64_lane_for_float_values
)

PYTHON_TESTS=(
  src.llvm_py.tests.test_runtime_data_dispatch_policy
  src.llvm_py.tests.test_collection_method_call
  src.llvm_py.tests.test_boxcall_collection_policy
  src.llvm_py.tests.test_rawarray_manifest_lock
)

echo "[k2-core-rawarray-acceptance] running explicit RawArray acceptance pack"
echo "[k2-core-rawarray-acceptance] --- Rust/kernel RawArray acceptance ---"

run_rust_tests() {
  local package=$1 inventory name matched summary
  shift
  local command=(cargo test -q --profile quick --config profile.quick.package.nyash-rust.opt-level=0 --lib -p "$package")
  local exact=()
  inventory=$("${command[@]}" -- --list)
  for name in "$@"; do
    matched=$(awk -v test="$name" '$2 == "test" {
      split($1, path, "::")
      if (path[length(path)] == test ":") { sub(/:$/, "", $1); print $1 }
    }' <<< "$inventory")
    if [[ -z "$matched" || "$matched" == *$'\n'* ]]; then
      echo "[k2-core-rawarray-acceptance] expected exactly one test for $package::$name, found: ${matched:-0}" >&2
      return 1
    fi
    echo "[k2-core-rawarray-acceptance] >>> $package:$matched"
    exact+=("$matched")
  done
  summary=$("${command[@]}" -- --exact --test-threads=1 "${exact[@]}") || {
    printf '%s\n' "$summary" >&2
    return 1
  }
  printf '%s\n' "$summary"
  if ! grep -Fq -- "test result: ok. ${#exact[@]} passed; 0 failed; 0 ignored;" <<< "$summary"; then
    echo "[k2-core-rawarray-acceptance] selected tests did not all run in $package" >&2
    return 1
  fi
}

run_rust_tests nyash_kernel "${KERNEL_TESTS[@]}"
run_rust_tests nyash-rust "${LANE_TESTS[@]}"

echo "[k2-core-rawarray-acceptance] --- Python lowering/manifest drift pack ---"
rc=0
PYTHONPATH=src/llvm_py:src llvmlite_python -m unittest "${PYTHON_TESTS[@]}" || rc=$?
case "$rc" in
  0) ;;
  127) echo "[k2-core-rawarray-acceptance] SKIP: no interpreter provides llvmlite; python keep-lane pack deferred" ;;
  *) exit "$rc" ;;
esac

echo "[k2-core-rawarray-acceptance] ok"
