#!/bin/bash
# Phase 96x C1e: FileBox missing-open witness (public MIR)
#
# Contract:
# 1) emit-mir-json must contain FileBox.open(path, mode) mir_call args=2/3.
# The authored exit value is registered in the corpus manifest.

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
source "$(dirname "$0")/../../../lib/plugin_pilot_common.sh"
require_env || exit 2

SMOKE_NAME="phase96x_filebox_missing_open_vm"
FIXTURE="$NYASH_ROOT/apps/tests/phase96x_filebox_missing_open_min.hako"
WORK_DIR="$(mktemp -d -t phase96x_filebox_missing_open.XXXXXX)"
EMIT_LOG="$WORK_DIR/emit.log"
MIR_JSON="$WORK_DIR/output.mir.json"

cleanup() {
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

require_fixture_file "$SMOKE_NAME" "$FIXTURE" || exit 1

EXT="$(detect_lib_ext)"
FILEBOX_LIB_NAME="$(lib_name_for nyash_filebox_plugin "$EXT")"
FILEBOX_LIB_PATH="$NYASH_ROOT/plugins/nyash-filebox-plugin/$FILEBOX_LIB_NAME"

if [ ! -f "$FILEBOX_LIB_PATH" ]; then
  build_plugin_release_checked "$SMOKE_NAME" "filebox" "$FILEBOX_LIB_PATH" -p nyash-filebox-plugin || exit 1
fi

append_filebox_toml "$FILEBOX_LIB_NAME" "$FILEBOX_LIB_PATH" 0 > "$WORK_DIR/nyash.toml"
cp "$FIXTURE" "$WORK_DIR/main.hako"
rm -f "$WORK_DIR/missing_input.txt"

set +e
(
  cd "$WORK_DIR"
  "$NYASH_BIN" --emit-mir-json "$MIR_JSON" ./main.hako >"$EMIT_LOG" 2>&1
)
EMIT_RC=$?
set -e

if [ "$EMIT_RC" -ne 0 ]; then
  tail -n 80 "$EMIT_LOG" || true
  test_fail "$SMOKE_NAME: emit-mir-json failed rc=$EMIT_RC"
  exit 1
fi

if ! jq -e '.functions[] | select(.name=="main") | .blocks[] | .instructions[] | select((.op=="mir_call" and .mir_call.callee.type=="Method" and .mir_call.callee.box_name=="FileBox" and .mir_call.callee.name=="open" and (((.mir_call.args|length)==2) or ((.mir_call.args|length)==3))) or (.op=="boxcall" and .method=="open" and (((.args|length)==2) or ((.args|length)==3))))' "$MIR_JSON" >/dev/null; then
  test_fail "$SMOKE_NAME: MIR missing FileBox.open(path,mode) mir_call args=2/3 shape"
  exit 1
fi

test_pass "$SMOKE_NAME: FileBox.open MIR shape"
