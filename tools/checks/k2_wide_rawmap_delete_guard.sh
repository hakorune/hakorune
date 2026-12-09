#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"
source tools/checks/lib/cargo_test_filter_group.sh
source "$ROOT_DIR/tools/checks/lib/llvmlite_python.sh"

RUST_TESTS=(
  delete_raw_alias_keeps_contract
)

PYTHON_TESTS=(
  src.llvm_py.tests.test_collection_method_call
  src.llvm_py.tests.test_boxcall_collection_policy
  src.llvm_py.tests.test_rawmap_first_slice_lock
)

MAP_SLOT_MUTATE_FILE="crates/nyash_kernel/src/plugin/map_slot_mutate.rs"
MAP_ALIASES_FILE="crates/nyash_kernel/src/plugin/map_aliases.rs"
MIR_COLLECTION_FILE="src/llvm_py/instructions/mir_call/collection_method_call.py"
BOXCALL_COLLECTION_FILE="src/llvm_py/instructions/boxcall_runtime_data.py"
METHOD_CALL_FILE="src/llvm_py/instructions/mir_call/method_call.py"

echo "[k2-wide-rawmap-delete] running narrow RawMap delete acceptance pack"
echo "[k2-wide-rawmap-delete] --- Rust/kernel RawMap delete acceptance ---"

for test_name in "${RUST_TESTS[@]}"; do
  echo "[k2-wide-rawmap-delete] >>> ${test_name}"
  cargo_guard_test_quick -p nyash_kernel "${test_name}" -- --nocapture
done

echo "[k2-wide-rawmap-delete] --- Python lowering lock ---"
rc=0
PYTHONPATH=src/llvm_py:src llvmlite_python -m unittest "${PYTHON_TESTS[@]}" || rc=$?
case "$rc" in
  0) ;;
  127) echo "[k2-wide-rawmap-delete] SKIP: no interpreter provides llvmlite; python keep-lane pack deferred" ;;
  *) exit "$rc" ;;
esac

echo "[k2-wide-rawmap-delete] --- route lock ---"
rg -F -q 'pub(super) fn map_slot_delete_any(handle: i64, key_any: i64) -> i64' "$MAP_SLOT_MUTATE_FILE"
rg -F -q 'nyash.map.delete_hh' "$MAP_ALIASES_FILE"
rg -F -q 'method_name == MAP_METHOD_DELETE' "$MIR_COLLECTION_FILE"
rg -F -q 'method in {"get", "push", "set", "has", "clear", "delete"}' "$METHOD_CALL_FILE"
rg -F -q 'method_name == "delete"' "$BOXCALL_COLLECTION_FILE"

echo "[k2-wide-rawmap-delete] ok"
