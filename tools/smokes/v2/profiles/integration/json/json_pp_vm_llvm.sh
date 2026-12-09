#!/bin/bash
# json_pp_vm_llvm.sh — Example app parity: JSON pretty printer (VM vs LLVM)

source "$(dirname "$0")/../../../lib/test_runner.sh"
export SMOKES_USE_PYVM=0
require_env || exit 2
preflight_plugins || exit 2

APP_DIR="$NYASH_ROOT/apps/examples/json_pp"

output_vm=$(run_smoke_exe "$APP_DIR/main.hako" --dev)

# LLVM availability check (skip when unavailable)
if ! can_run_llvm; then
  test_skip "LLVM backend not available in this build"; exit 0
fi

NYASH_LLVM_USE_HARNESS=1 output_llvm=$(run_nyash_llvm "$APP_DIR/main.hako" --dev)

compare_outputs "$output_vm" "$output_llvm" "json_pp_vm_llvm" || exit 1

