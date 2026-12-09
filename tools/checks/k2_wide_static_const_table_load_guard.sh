#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"
source tools/checks/lib/cargo_test_filter_group.sh
echo "[k2-wide-static-const-table-load] running M11b-load guard"
cargo_guard_test_quick -j 1 --lib static_const_table_load
echo "[k2-wide-static-const-table-load] --- load acceptance ---"

rg -F -q 'StaticDataLoad' src/mir/instruction.rs
rg -F -q 'StaticDataLoad' src/mir/contracts/backend_core_ops/vocabulary.rs
rg -F -q 'static_data_load' src/runner/mir_json_emit/emitters/basic.rs
rg -F -q 'static_data_load' lang/src/shared/backend/ll_emit/ll_text_emit_box.hako

echo "[k2-wide-static-const-table-load] ok"
