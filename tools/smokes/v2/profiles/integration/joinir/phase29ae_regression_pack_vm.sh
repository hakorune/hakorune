#!/bin/bash
# phase29ae_regression_pack_vm.sh - JoinIR regression pack entrypoint (VM)

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

PHASE29AE_RUN_TIMEOUT_SECS="${PHASE29AE_RUN_TIMEOUT_SECS:-30}"

dump_adopt_env_on_failure() {
    # NOTE: Keep this list short and stable; these flags are a common source of "wrong hypothesis" failures.
    log_error "env(adopt): NYASH_OPERATOR_BOX_COMPARE_ADOPT=${NYASH_OPERATOR_BOX_COMPARE_ADOPT:-<unset>} NYASH_OPERATOR_BOX_ADD_ADOPT=${NYASH_OPERATOR_BOX_ADD_ADOPT:-<unset>} NYASH_VM_TOLERATE_VOID=${NYASH_VM_TOLERATE_VOID:-<unset>}"
}

run_filter() {
    local label="$1"
    local filter="$2"
    local filter_regex="/${filter}\\.sh$"
    local args=("--profile" "integration" "--filter" "$filter_regex")

    if [ "${PREFLIGHT_DONE:-0}" = "1" ]; then
        args+=("--skip-preflight")
    else
        PREFLIGHT_DONE=1
    fi

    log_info "phase29ae_regression_pack_vm: ${label} (${filter_regex})"
    if ! RUN_TIMEOUT_SECS="$PHASE29AE_RUN_TIMEOUT_SECS" bash "$NYASH_ROOT/tools/smokes/v2/run.sh" "${args[@]}"; then
        dump_adopt_env_on_failure
        log_error "phase29ae_regression_pack_vm: ${label} failed"
        return 1
    fi

    return 0
}

run_filter "loop_break_body_local_vm" "loop_break_body_local_vm" || exit 1
run_filter "loop_break_body_local_seg_vm" "loop_break_body_local_seg_vm" || exit 1
run_filter "loop_break_realworld" "loop_break_realworld_vm" || exit 1
run_filter "loop_break_subset" "loop_break_plan_subset_vm" || exit 1
run_filter "loop_break_release_adopt_vm" "loop_break_release_adopt_vm" || exit 1
run_filter "loop_true_early_exit_vm" "loop_true_early_exit_vm" || exit 1
run_filter "loop_true_early_exit_strict_shadow_vm" "loop_true_early_exit_strict_shadow_vm" || exit 1
run_filter "loop_true_early_exit_release_adopt_vm" "loop_true_early_exit_release_adopt_vm" || exit 1
run_filter "scan_with_init_pack_vm" "scan_with_init_regression_pack_vm" || exit 1
run_filter "split_scan_pack_vm" "split_scan_regression_pack_vm" || exit 1

log_success "phase29ae_regression_pack_vm: all JoinIR regression filters passed"
exit 0
