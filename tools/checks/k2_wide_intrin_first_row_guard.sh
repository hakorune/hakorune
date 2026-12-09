#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

INTRIN_CORE_FILE="lang/src/runtime/substrate/intrin/intrin_core_box.hako"
HOSTBRIDGE_FILE="lang/c-abi/include/hako_hostbridge.h"
KERNEL_FILE="lang/c-abi/shims/hako_kernel.c"

echo "[k2-wide-intrin-first-row] running narrow Intrin first-row acceptance pack"

echo "[k2-wide-intrin-first-row] --- substrate/native route lock ---"
rg -F -q 'clz_i64(value)' "$INTRIN_CORE_FILE"
rg -F -q 'ctz_i64(value)' "$INTRIN_CORE_FILE"
rg -F -q 'popcnt_i64(value)' "$INTRIN_CORE_FILE"
rg -F -q 'externcall "hako_intrin_clz_i64"(value)' "$INTRIN_CORE_FILE"
rg -F -q 'externcall "hako_intrin_ctz_i64"(value)' "$INTRIN_CORE_FILE"
rg -F -q 'externcall "hako_intrin_popcnt_i64"(value)' "$INTRIN_CORE_FILE"
rg -F -q '[freeze:contract][intrin/non-negative-i64]' "$INTRIN_CORE_FILE"
rg -F -q 'int64_t     hako_intrin_clz_i64(int64_t x);' "$HOSTBRIDGE_FILE"
rg -F -q 'int64_t hako_intrin_clz_i64(int64_t x)' "$KERNEL_FILE"
rg -F -q 'int64_t hako_intrin_ctz_i64(int64_t x)' "$KERNEL_FILE"
rg -F -q 'int64_t hako_intrin_popcnt_i64(int64_t x)' "$KERNEL_FILE"

echo "[k2-wide-intrin-first-row] ok"
