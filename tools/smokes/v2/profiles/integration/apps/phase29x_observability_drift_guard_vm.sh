#!/bin/bash
# Phase 29x X61: observability drift guard gate
#
# Contract pin:
# - Check that the retained leak tracker keeps its five category names and order.

set -euo pipefail

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

run_step() {
    local cmd="$1"
    if ! bash "$NYASH_ROOT/$cmd"; then
        test_fail "phase29x_observability_drift_guard_vm: step failed: $cmd"
        exit 1
    fi
}

run_step "tools/checks/phase29x_observability_drift_guard.sh"

test_pass "phase29x_observability_drift_guard_vm: PASS (X61 observability drift locked)"
