#!/bin/bash
# phase29bq_hako_mirbuilder_quick_suite_vm.sh
# Quick verification bundle for .hako parser/mirbuilder changes.
#
# Default: direct MIR emission for cleanup_only_min.
#
# Options:
#   --with-stage1  Include stage1_cli internal-only emit milestone check
#   --with-bq      Include phase29bq fast gate (--only bq)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../../../../.." && pwd)" # tools/
source "$ROOT_DIR/smokes/v2/lib/test_runner.sh"
require_env || exit 2

RUN_STAGE1=0
RUN_BQ=0

usage() {
  cat >&2 <<'EOF'
Usage:
  phase29bq_hako_mirbuilder_quick_suite_vm.sh [--with-stage1] [--with-bq]

Examples:
  bash tools/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_quick_suite_vm.sh
  bash tools/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_quick_suite_vm.sh --with-stage1
  bash tools/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_quick_suite_vm.sh --with-stage1 --with-bq
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --with-stage1)
      RUN_STAGE1=1
      shift
      ;;
    --with-bq)
      RUN_BQ=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "[FAIL] unknown option: $1" >&2
      usage
      exit 2
      ;;
  esac
done

summarize_step_log() {
  local label="$1"
  local log="$2"
  local summary
  summary="$(grep -E '^\[PASS\]|^\[OK\] MIR JSON written|^RC: 0|^RC=0' "$log" | tail -n "${HAKO_MIRBUILDER_QUICK_SUITE_SUCCESS_TAIL:-8}" || true)"
  if [ -n "$summary" ]; then
    printf '%s\n' "$summary"
  else
    echo "[PASS] $label"
  fi
}

run_step() {
  local label="$1"
  shift
  local slug
  local log
  slug="$(printf '%s' "$label" | tr -c 'A-Za-z0-9._-' '_' | sed 's/_$//')"
  log="/tmp/phase29bq_hako_mirbuilder_quick_suite_${slug}_$$.log"
  echo "[INFO] $label"
  echo "[INFO] log: $log"
  if "$@" >"$log" 2>&1; then
    summarize_step_log "$label" "$log"
    return 0
  else
    local rc=$?
    echo "[FAIL] $label (rc=$rc log=$log)" >&2
    tail -n "${HAKO_MIRBUILDER_QUICK_SUITE_FAILURE_TAIL:-160}" "$log" >&2 || true
    return "$rc"
  fi
}

run_step "internal-only emit: cleanup_only_min" \
  bash "$ROOT_DIR/smokes/v2/lib/emit_mir_route.sh" \
  --route hako-mainline \
  --timeout-secs 60 \
  --input "$NYASH_ROOT/apps/tests/phase29bq_selfhost_cleanup_only_min.hako" \
  --out "/tmp/phase29bq_cleanup_only_internal.mir.json"

if [ "$RUN_STAGE1" -eq 1 ]; then
  run_step "internal-only emit milestone: stage1_cli" \
    bash "$ROOT_DIR/smokes/v2/lib/emit_mir_route.sh" \
    --route hako-mainline \
    --timeout-secs 120 \
    --input "$NYASH_ROOT/lang/src/runner/stage1_cli.hako" \
    --out "/tmp/stage1_cli_fullbuilder.mir.json"
fi

if [ "$RUN_BQ" -eq 1 ]; then
  run_step "fast gate: phase29bq --only bq" \
    bash "$ROOT_DIR/smokes/v2/profiles/integration/joinir/phase29bq_fast_gate_vm.sh" --only bq
fi

echo "[PASS] phase29bq_hako_mirbuilder_quick_suite_vm: PASS (with_stage1=$RUN_STAGE1 with_bq=$RUN_BQ)"
