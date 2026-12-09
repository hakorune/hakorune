#!/usr/bin/env bash
# Check the authored RC/GC exit values using closed EXEs.
set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

CASES_FILE="$NYASH_ROOT/tools/checks/rc_gc_alignment_g5_mode_invariance_cases.txt"
RUN_TIMEOUT_SECS="${RUN_TIMEOUT_SECS:-45}"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
export NYASH_DISABLE_PLUGINS=1

run_case() {
    local mode="$1" rc=0
    NYASH_GC_MODE="$mode" timeout "$RUN_TIMEOUT_SECS" "$WORK_DIR/program" >"$WORK_DIR/run.log" 2>&1 || rc=$?
    if [ "$rc" -ne "$expected_exit" ]; then
        tail -n 120 "$WORK_DIR/run.log" >&2
        test_fail "rc_gc_alignment_g5_mode_invariance_vm_llvm: $case_id mode=$mode expected=$expected_exit got=$rc"
        return 1
    fi
}

bash "$NYASH_ROOT/tools/checks/rc_gc_alignment_g5_mode_invariance_guard.sh"

while IFS='|' read -r case_id fixture_rel expected_exit focus; do
    if [[ -z "$case_id" || "$case_id" == \#* ]]; then
        continue
    fi
    if ! timeout "$RUN_TIMEOUT_SECS" "$NYASH_BIN" --backend mir --verify \
        --emit-exe "$WORK_DIR/program" --emit-exe-nyrt "${NYASH_EMIT_EXE_NYRT:-$NYASH_ROOT/target/release}" \
        "$NYASH_ROOT/$fixture_rel" >"$WORK_DIR/build.log" 2>&1; then
        tail -n 120 "$WORK_DIR/build.log" >&2
        test_fail "rc_gc_alignment_g5_mode_invariance_vm_llvm: closed EXE build failed for $case_id"
        exit 1
    fi
    for mode in rc+cycle off; do
        run_case "$mode"
    done
done < "$CASES_FILE"

test_pass "rc_gc_alignment_g5_mode_invariance_vm_llvm: authored closed EXE exits confirmed"
