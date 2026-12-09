#!/bin/bash
# phase29bq_hako_program_json_contract_pin_vm.sh
# Program(JSON v0) contract pin for source emission.
#
# Contract targets:
# - Print node shape
# - Expr(Call env.console.log(...)) shape
# - If node shape (R4 minimal)
# - Loop node shape (R5 minimal)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../../../../.." && pwd)" # tools/
source "$ROOT_DIR/smokes/v2/lib/test_runner.sh"
source "$ROOT_DIR/smokes/v2/lib/stageb_helpers.sh"
require_env || exit 2

export HAKO_JOINIR_PLANNER_REQUIRED=1

FIXTURE_EXPR_CALL="$NYASH_ROOT/apps/tests/phase29bq_hako_mirbuilder_phase4_local_print_var_min.hako"
FIXTURE_IF="$NYASH_ROOT/apps/tests/phase29bq_hako_mirbuilder_phase10_local_if_return_min.hako"
FIXTURE_LOOP="$NYASH_ROOT/apps/tests/phase29bq_hako_mirbuilder_phase11_local_loop_return_var_min.hako"

TMP_DIR="${PHASE29BQ_FAST_LOG_DIR:-/tmp}"
RUN_ID="phase29bq_hako_program_json_contract_pin_${$}"

# 1) Print node shape (hand-crafted Program JSON v0)
PJSON_PRINT="$TMP_DIR/${RUN_ID}_print_node.json"
cat >"$PJSON_PRINT" <<'JSON'
{"version":0,"kind":"Program","body":[{"name":"x","expr":{"value":7,"type":"Int"},"type":"Local"},{"expr":{"name":"x","type":"Var"},"type":"Print"},{"expr":{"value":0,"type":"Int"},"type":"Return"}]}
JSON
if ! rg -n '"type":"Print"' "$PJSON_PRINT" >/dev/null; then
  echo "[FAIL] print_node: Program JSON contract missing Print node" >&2
  exit 1
fi

# 2) Expr(Call env.console.log(...)) shape from Stage-0 emit
PJSON_EXPR_CALL="$TMP_DIR/${RUN_ID}_expr_call_node.json"
stageb_emit_program_json_v0_fixture "$PJSON_EXPR_CALL" "$FIXTURE_EXPR_CALL"
if ! rg -n '"type":"Expr"' "$PJSON_EXPR_CALL" >/dev/null; then
  echo "[FAIL] expr_call_node: Program JSON contract missing Expr node" >&2
  exit 1
fi
if ! rg -n '"name":"env\.console\.log"' "$PJSON_EXPR_CALL" >/dev/null; then
  echo "[FAIL] expr_call_node: Program JSON contract missing env.console.log call" >&2
  exit 1
fi

# 3) If node shape from Stage-0 emit
PJSON_IF="$TMP_DIR/${RUN_ID}_if_node.json"
stageb_emit_program_json_v0_fixture "$PJSON_IF" "$FIXTURE_IF"
if ! rg -n '"type":"If"' "$PJSON_IF" >/dev/null; then
  echo "[FAIL] if_node: Program JSON contract missing If node" >&2
  exit 1
fi

# 4) Loop node shape from Stage-0 emit
PJSON_LOOP="$TMP_DIR/${RUN_ID}_loop_node.json"
stageb_emit_program_json_v0_fixture "$PJSON_LOOP" "$FIXTURE_LOOP"
if ! rg -n '"type":"Loop"' "$PJSON_LOOP" >/dev/null; then
  echo "[FAIL] loop_node: Program JSON contract missing Loop node" >&2
  exit 1
fi
if ! rg -n '"op":"<"' "$PJSON_LOOP" >/dev/null; then
  echo "[FAIL] loop_node: Program JSON contract missing Loop Compare '<' op" >&2
  exit 1
fi

echo "[PASS] hako_program_json_contract_pin: PASS"
