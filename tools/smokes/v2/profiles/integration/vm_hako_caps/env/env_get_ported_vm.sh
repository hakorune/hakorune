#!/bin/bash
# Public MIR shape retained from the capability smoke.

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
source "$(dirname "$0")/../lib/vm_hako_caps_common.sh"
require_env || exit 2

SMOKE_NAME="vm_hako_caps_env_get_ported_vm"
RUN_TIMEOUT_SECS="${RUN_TIMEOUT_SECS:-60}"
TMP_DIR="$(mktemp -d)"
TMP_MIR="$TMP_DIR/mir.json"
trap 'rm -rf "$TMP_DIR"' EXIT

if [ "$#" -gt 0 ]; then
  INPUT="$1"
else
  INPUT="$TMP_DIR/env_get.hako"
  cat >"$INPUT" <<'HAKO'
static box Main {
  main() {
    local value = externcall "env.get/1"("RVP_C05_ENV_KEY")
    return 0
  }
}
HAKO
fi

vm_hako_caps_require_fixture "$SMOKE_NAME" "$INPUT" || exit 1

vm_hako_caps_emit_mir_or_fail "$SMOKE_NAME" "$RUN_TIMEOUT_SECS" "$TMP_MIR" "$INPUT" || exit 1
vm_hako_caps_assert_mir_jq \
  "$SMOKE_NAME" \
  "$TMP_MIR" \
  '.functions[] | select(.name=="main") | .blocks[] | .instructions[] | select((.op=="mir_call" and .mir_call.callee.type=="Extern" and .mir_call.callee.name=="env.get/1") or (.op=="call" and .callee.type=="Global" and .callee.name=="env.get/1"))' \
  "MIR missing extern env.get/1 shape" || exit 1

test_pass "$SMOKE_NAME: MIR contract"
