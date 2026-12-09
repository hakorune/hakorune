#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

ATOMIC_CORE_FILE="lang/src/runtime/substrate/atomic/atomic_core_box.hako"

echo "[k2-wide-atomic-first-row] running narrow Atomic first-row acceptance pack"

echo "[k2-wide-atomic-first-row] --- substrate route lock ---"
rg -F -q 'fence_i64()' "$ATOMIC_CORE_FILE"
rg -F -q 'externcall "hako_barrier_touch_i64"(0)' "$ATOMIC_CORE_FILE"
rg -F -q '[vm/adapter/atomic:fence_i64]' "$ATOMIC_CORE_FILE"
rg -F -q 'order_seq_cst_i64()' "$ATOMIC_CORE_FILE"
rg -F -q 'is_valid_order_i64(order)' "$ATOMIC_CORE_FILE"
rg -F -q 'fence_order_i64(order)' "$ATOMIC_CORE_FILE"
rg -F -q 'externcall "hako_barrier_touch_i64"(order)' "$ATOMIC_CORE_FILE"
rg -F -q '[vm/adapter/atomic:fence_order_i64]' "$ATOMIC_CORE_FILE"

echo "[k2-wide-atomic-first-row] ok"
