#!/bin/bash
# phase21_5_perf_direct_emit_dominance_block_vm.sh
#
# Contract pin:
# - direct emit routes (`--emit-mir-json` / `--emit-exe`) must fail-fast on verifier errors.
# - matrix: route=mir × emit=mir|exe

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

SMOKE_NAME="phase21_5_perf_direct_emit_dominance_block_vm"
BENCH="$NYASH_ROOT/benchmarks/bench_box_create_destroy.hako"
HAKO_BIN="${NYASH_BIN:-$NYASH_ROOT/target/release/hakorune}"

if [ ! -f "$BENCH" ]; then
  test_fail "$SMOKE_NAME: benchmark missing: $BENCH"
  exit 2
fi
if [ ! -x "$HAKO_BIN" ]; then
  test_fail "$SMOKE_NAME: hakorune binary missing: $HAKO_BIN"
  exit 2
fi

TMP_DIRECT_MIR_ROUTE_MIR="$(mktemp "/tmp/${SMOKE_NAME}.XXXXXX.direct.mir_route.mir.json")"
TMP_DIRECT_MIR_ROUTE_MIR_LOG="$(mktemp "/tmp/${SMOKE_NAME}.XXXXXX.direct.mir_route.mir.log")"
TMP_DIRECT_MIR_ROUTE_EXE="$(mktemp "/tmp/${SMOKE_NAME}.XXXXXX.direct.mir_route.exe")"
TMP_DIRECT_MIR_ROUTE_EXE_LOG="$(mktemp "/tmp/${SMOKE_NAME}.XXXXXX.direct.mir_route.exe.log")"
cleanup() {
  rm -f \
    "$TMP_DIRECT_MIR_ROUTE_MIR" "$TMP_DIRECT_MIR_ROUTE_MIR_LOG" \
    "$TMP_DIRECT_MIR_ROUTE_EXE" "$TMP_DIRECT_MIR_ROUTE_EXE_LOG" >/dev/null 2>&1 || true
}
trap cleanup EXIT

run_expect_failfast() {
  local label="$1"
  local route="$2"
  local contract_tag="$3"
  local log_file="$4"
  shift 4

  set +e
  "$HAKO_BIN" "$@" >"$log_file" 2>&1
  local rc=$?
  set -e

  if [ "$rc" -eq 0 ]; then
    test_fail "$SMOKE_NAME: ${label} unexpectedly succeeded"
    exit 1
  fi
  if ! grep -Fq "[freeze:contract][${contract_tag}] route=${route} errors=" "$log_file"; then
    test_fail "$SMOKE_NAME: ${label} missing freeze contract tag"
    exit 1
  fi
  if ! grep -Fq "[${contract_tag}] route=${route} detail=" "$log_file"; then
    test_fail "$SMOKE_NAME: ${label} missing verifier detail tag"
    exit 1
  fi
}

# 1) direct emit matrix must fail-fast on verifier errors.
run_expect_failfast "route=mir emit-mir" "mir" "emit-mir/direct-verify" "$TMP_DIRECT_MIR_ROUTE_MIR_LOG" \
  --backend mir --emit-mir-json "$TMP_DIRECT_MIR_ROUTE_MIR" "$BENCH"
run_expect_failfast "route=mir emit-exe" "mir" "emit-exe/direct-verify" "$TMP_DIRECT_MIR_ROUTE_EXE_LOG" \
  --backend mir --emit-exe "$TMP_DIRECT_MIR_ROUTE_EXE" "$BENCH"

test_pass "$SMOKE_NAME"
