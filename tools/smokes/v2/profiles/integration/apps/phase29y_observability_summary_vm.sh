#!/usr/bin/env bash
# Check that a closed EXE emits native GC metrics only when enabled.
set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

FIXTURE="$NYASH_ROOT/apps/selfhost-minimal/main.hako"
RUN_TIMEOUT_SECS="${RUN_TIMEOUT_SECS:-30}"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
export NYASH_DISABLE_PLUGINS=1 NYASH_GC_MODE=rc+cycle

if ! timeout "$RUN_TIMEOUT_SECS" "$NYASH_BIN" --backend mir --verify \
    --emit-exe "$WORK_DIR/program" --emit-exe-nyrt "${NYASH_EMIT_EXE_NYRT:-$NYASH_ROOT/target/release}" \
    "$FIXTURE"; then
  test_fail "observability: could not build the closed EXE"
  exit 1
fi

if ! NYASH_GC_METRICS=0 timeout "$RUN_TIMEOUT_SECS" "$WORK_DIR/program" >"$WORK_DIR/off" 2>&1 ||
   ! NYASH_GC_METRICS=1 NYASH_GC_COLLECT_SP=1 timeout "$RUN_TIMEOUT_SECS" "$WORK_DIR/program" >"$WORK_DIR/on" 2>&1; then
  cat "$WORK_DIR/off" "$WORK_DIR/on" 2>/dev/null >&2 || true
  test_fail "observability: closed EXE did not exit successfully"
  exit 1
fi

if grep -Fq '[GC] metrics:' "$WORK_DIR/off" ||
   ! grep -Eq '^\[GC\] metrics: .* mode=rc\+cycle ' "$WORK_DIR/on"; then
  cat "$WORK_DIR/off" "$WORK_DIR/on" 2>/dev/null >&2 || true
  test_fail "observability: native GC metrics did not follow the toggle"
  exit 1
fi

test_pass "phase29y observability: closed EXE GC metrics toggle"
