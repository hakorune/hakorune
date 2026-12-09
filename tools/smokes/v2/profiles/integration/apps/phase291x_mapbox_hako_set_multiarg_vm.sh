#!/bin/bash
# Phase 291x: vm-hako MapBox.set duplicate-receiver BoxCall smoke.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
if ROOT_GIT=$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel 2>/dev/null); then
  ROOT="$ROOT_GIT"
else
  ROOT="$(cd "$SCRIPT_DIR/../../../../../../.." && pwd)"
fi

source "$ROOT/tools/smokes/v2/lib/test_runner.sh"
source "$ROOT/tools/smokes/v2/profiles/integration/vm_hako_caps/lib/vm_hako_caps_common.sh"
require_env || exit 2

SMOKE_NAME="phase291x_mapbox_hako_set_multiarg_vm"
INPUT="${1:-$ROOT/apps/tests/phase291x_mapbox_hako_set_multiarg_min.hako}"
RUN_TIMEOUT_SECS="${RUN_TIMEOUT_SECS:-30}"
TMP_MIR="$(mktemp /tmp/phase291x_mapbox_set.XXXXXX.json)"
cleanup() {
  rm -f "$TMP_MIR"
}
trap cleanup EXIT

vm_hako_caps_require_fixture "$SMOKE_NAME" "$INPUT" || exit 1

set +e
EMIT_OUT=$(vm_hako_caps_timeout_profile "$RUN_TIMEOUT_SECS" \
  env NYASH_MIR_UNIFIED_CALL=1 "$NYASH_BIN" --emit-mir-json "$TMP_MIR" "$INPUT" 2>&1)
EMIT_RC=$?
set -e
if [ "$EMIT_RC" -ne 0 ]; then
  echo "$EMIT_OUT" | tail -n 120 >&2 || true
  test_fail "$SMOKE_NAME: unified emit failed rc=$EMIT_RC"
  exit 1
fi
if ! jq -e '.functions[]?.blocks[]?.instructions[]? | select(.op=="mir_call" and .mir_call.callee.type=="Method" and .mir_call.callee.box_name=="MapBox" and .mir_call.callee.name=="set" and (.mir_call.args|length)==3)' \
  "$TMP_MIR" >/dev/null 2>&1; then
  jq '.functions[]?.blocks[]?.instructions[]? | select(.op=="mir_call")' "$TMP_MIR" >&2 || true
  test_fail "$SMOKE_NAME: MIR missing MapBox.set duplicate-receiver shape"
  exit 1
fi

test_pass "$SMOKE_NAME: MIR contract"
