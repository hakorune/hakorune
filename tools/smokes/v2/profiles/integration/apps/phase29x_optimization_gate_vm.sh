#!/bin/bash
# Phase 29x X65: optimization gate integration + rollback lock
#
# Contract pin:
# - Replay X63 and X64 optimization contracts via one command.
# - Keep rollback switch (`--no-optimize`) alive via explicit probe fixture.

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

run_step() {
    local cmd="$1"
    if ! bash "$NYASH_ROOT/$cmd"; then
        test_fail "phase29x_optimization_gate_vm: step failed: $cmd"
        exit 1
    fi
}

run_step "tools/checks/phase29x_optimization_gate_guard.sh"
run_step "tools/smokes/v2/profiles/integration/apps/phase29x_optimization_allowlist_lock_vm.sh"
run_step "tools/smokes/v2/profiles/integration/apps/phase29x_optimization_parity_fixtures_vm.sh"

test_pass "phase29x_optimization_gate_vm: PASS (X65 optimization gate + rollback lock)"
