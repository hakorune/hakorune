#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../../../lib/test_runner.sh"
source "$(dirname "$0")/../../../../lib/llvm_backend_runtime_proof_common.sh"
require_env || exit 2

llvm_backend_runtime_run_case "extern provider MIR fixture" \
  "$NYASH_ROOT/apps/tests/hello_simple_llvm_native_probe.mir.json" 0
