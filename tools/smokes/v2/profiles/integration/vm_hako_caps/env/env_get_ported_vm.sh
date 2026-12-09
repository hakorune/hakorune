#!/bin/bash
# Public MIR shape retained from the capability smoke.

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
source "$(dirname "$0")/../lib/vm_hako_caps_common.sh"
require_env || exit 2

SMOKE_NAME="vm_hako_caps_env_get_ported_vm"
INPUT="${1:-$NYASH_ROOT/apps/tests/vm_hako_caps/env_get_externcall_block_min.hako}"
RUN_TIMEOUT_SECS="${RUN_TIMEOUT_SECS:-60}"
TMP_MIR="$(mktemp /tmp/vm_hako_caps_c05.XXXXXX.json)"
cleanup() {
  rm -f "$TMP_MIR"
}
trap cleanup EXIT

vm_hako_caps_require_fixture "$SMOKE_NAME" "$INPUT" || exit 1

vm_hako_caps_emit_mir_or_fail "$SMOKE_NAME" "$RUN_TIMEOUT_SECS" "$TMP_MIR" "$INPUT" || exit 1
vm_hako_caps_assert_mir_jq \
  "$SMOKE_NAME" \
  "$TMP_MIR" \
  '.functions[] | select(.name=="main") | .blocks[] | .instructions[] | select((.op=="mir_call" and .mir_call.callee.type=="Extern" and .mir_call.callee.name=="env.get/1") or (.op=="call" and .callee.type=="Global" and .callee.name=="env.get/1"))' \
  "MIR missing extern env.get/1 shape" || exit 1

test_pass "$SMOKE_NAME: MIR contract"
