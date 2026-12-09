#!/bin/bash
# phase29bq_fast_gate_vm.sh - fast iteration gate for Phase 29bq (JoinIR/CorePlan)
#
# Run the Phase 29bq MIR, source and structure checks.
# The existing --only bq spelling selects the same checks.
#
# Logs:
# - Writes per-step logs to /tmp (or PHASE29BQ_FAST_LOG_DIR)
# - On failure prints "LOG: <path>" as the last line.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../../../../.." && pwd)" # tools/
LOG_DIR="${PHASE29BQ_FAST_LOG_DIR:-/tmp}"

source "$ROOT_DIR/smokes/v2/lib/test_runner.sh"
require_env || exit 2

if [ -n "${NYASH_BIN:-}" ] && [ -x "${NYASH_BIN}" ]; then
  BIN_VER="$("${NYASH_BIN}" --version 2>/dev/null | head -n 1 || true)"
  echo "[INFO] NYASH_BIN=${NYASH_BIN} ${BIN_VER}"
fi

usage() {
  echo "Usage: phase29bq_fast_gate_vm.sh [--only bq]" >&2
}

case "$*" in
  ""|"--only bq") ;;
  -h|--help) usage; exit 0 ;;
  *) usage; exit 2 ;;
esac

FAST_VERBOSE="${PHASE29BQ_FAST_VERBOSE:-0}"

phase29bq_run_cmd() {
  # Normalize shell-script invocation to avoid exec-bit drift in tools/checks.
  if [ "$#" -gt 0 ] && [ -f "$1" ] && [[ "$1" == *.sh ]]; then
    local script="$1"
    shift
    bash "$script" "$@"
    return
  fi
  "$@"
}

run_step() {
  local step_name="$1"
  local log_path="$2"
  shift 2

  if [ "$FAST_VERBOSE" = "1" ]; then
    if ! phase29bq_run_cmd "$@" 2>&1 | tee "$log_path"; then
      echo "[FAIL] gate failed: $step_name"
      echo "LOG: $log_path"
      return 1
    fi
    return 0
  fi

  if ! phase29bq_run_cmd "$@" >"$log_path" 2>&1; then
    echo "[FAIL] gate failed: $step_name"
    echo "LOG: $log_path"
    echo "[INFO] last log lines ($step_name):"
    tail -n 80 "$log_path" || true
    return 1
  fi

  echo "[PASS] $step_name"
  return 0
}

RUN_ID="phase29bq_fast_gate_${$}"
LOG_HAKO_MIRBUILDER_PHASE0_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_phase0_pin.log"
LOG_HAKO_MIRBUILDER_CLEANUP_TRY_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_cleanup_try_pin.log"
LOG_HAKO_MIRBUILDER_CLEANUP_TRY_FINALLY_LOCAL_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_cleanup_try_finally_local_pin.log"
LOG_HAKO_MIRBUILDER_CLEANUP_TRY_FINALLY_LOCAL_VAR_MISMATCH_REJECT_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_cleanup_try_finally_local_var_mismatch_reject_pin.log"
LOG_HAKO_MIRBUILDER_CLEANUP_TRY_REJECT_NONMINIMAL_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_cleanup_try_reject_nonminimal_pin.log"
LOG_HAKO_MIRBUILDER_MULTI_LOCAL_ACCEPT_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_multi_local_accept_pin.log"
LOG_HAKO_MIRBUILDER_MULTI_LOCAL_REJECT_PIN="$LOG_DIR/${RUN_ID}_hako_mirbuilder_multi_local_reject_pin.log"
LOG_HAKO_PROGRAM_JSON_CONTRACT_PIN="$LOG_DIR/${RUN_ID}_hako_program_json_contract_pin.log"
LOG_JOINIR_PORT04_PHI_EXIT_INVARIANT_LOCK="$LOG_DIR/${RUN_ID}_joinir_port04_phi_exit_invariant_lock.log"
LOG_PLAN_LOWER_ENTRY="$LOG_DIR/${RUN_ID}_plan_lower_entry.log"
LOG_COREPLAN_BOUNDARY="$LOG_DIR/${RUN_ID}_coreplan_boundary.log"
LOG_BUILDER_EMIT_VISIBILITY="$LOG_DIR/${RUN_ID}_builder_emit_visibility.log"
LOG_MIR_DIAGNOSTICS="$LOG_DIR/${RUN_ID}_mir_diagnostics.log"
LOG_MIR_NO_LOWERED_AWAY_EMITTERS="$LOG_DIR/${RUN_ID}_mir_no_lowered_away_emitters.log"
LOG_HAKO_MIRBUILDER_NO_HOSTBRIDGE="$LOG_DIR/${RUN_ID}_hako_mirbuilder_no_hostbridge.log"
LOG_JOINIR_PORT07_EXPR_PARITY_SEED="$LOG_DIR/${RUN_ID}_joinir_port07_expr_parity_seed.log"

run_bq_gates() {
  run_step "no_cross_layer_builder_emit" "$LOG_BUILDER_EMIT_VISIBILITY" \
    "$ROOT_DIR/checks/no_cross_layer_builder_emit.sh" || return 1

  run_step "mir_diagnostics_contract" "$LOG_MIR_DIAGNOSTICS" \
    "$ROOT_DIR/checks/mir_diagnostics_contract.sh" || return 1

  run_step "mir_no_lowered_away_emitters" "$LOG_MIR_NO_LOWERED_AWAY_EMITTERS" \
    "$ROOT_DIR/checks/mir_no_lowered_away_emitters.sh" || return 1

  run_step "no_unapproved_plan_lowerer_entry" "$LOG_PLAN_LOWER_ENTRY" \
    "$ROOT_DIR/checks/no_unapproved_plan_lowerer_entry.sh" || return 1

  run_step "no_unapproved_coreplan_boundary" "$LOG_COREPLAN_BOUNDARY" \
    "$ROOT_DIR/checks/no_unapproved_coreplan_boundary.sh" || return 1

  run_step "hako_mirbuilder_no_hostbridge" "$LOG_HAKO_MIRBUILDER_NO_HOSTBRIDGE" \
    "$ROOT_DIR/checks/hako_mirbuilder_no_hostbridge.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_phase0_pin_vm" "$LOG_HAKO_MIRBUILDER_PHASE0_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_phase0_pin_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_cleanup_try_min_vm" "$LOG_HAKO_MIRBUILDER_CLEANUP_TRY_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_cleanup_try_min_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_cleanup_try_finally_local_min_vm" "$LOG_HAKO_MIRBUILDER_CLEANUP_TRY_FINALLY_LOCAL_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_cleanup_try_finally_local_min_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_cleanup_try_finally_local_var_mismatch_reject_vm" "$LOG_HAKO_MIRBUILDER_CLEANUP_TRY_FINALLY_LOCAL_VAR_MISMATCH_REJECT_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_cleanup_try_finally_local_var_mismatch_reject_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_cleanup_try_reject_nonminimal_vm" "$LOG_HAKO_MIRBUILDER_CLEANUP_TRY_REJECT_NONMINIMAL_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_cleanup_try_reject_nonminimal_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_multi_local_accept_min_vm" "$LOG_HAKO_MIRBUILDER_MULTI_LOCAL_ACCEPT_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_multi_local_accept_min_vm.sh" || return 1

  run_step "phase29bq_hako_mirbuilder_multi_local_reject_vm" "$LOG_HAKO_MIRBUILDER_MULTI_LOCAL_REJECT_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_multi_local_reject_vm.sh" || return 1

  run_step "phase29bq_hako_program_json_contract_pin_vm" "$LOG_HAKO_PROGRAM_JSON_CONTRACT_PIN" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_hako_program_json_contract_pin_vm.sh" || return 1

  run_step "phase29bq_joinir_port04_phi_exit_invariant_lock_vm" "$LOG_JOINIR_PORT04_PHI_EXIT_INVARIANT_LOCK" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_joinir_port04_phi_exit_invariant_lock_vm.sh" || return 1

  run_step "phase29bq_joinir_port07_expr_parity_seed_vm" "$LOG_JOINIR_PORT07_EXPR_PARITY_SEED" \
    env RUN_TIMEOUT_SECS="${PHASE29BQ_PORT07_TIMEOUT_SECS:-180}" \
    "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_joinir_port07_expr_parity_seed_vm.sh" || return 1
  return 0
}

run_bq_gates
echo "[PASS] phase29bq_fast_gate_vm: PASS (mode=bq)"
