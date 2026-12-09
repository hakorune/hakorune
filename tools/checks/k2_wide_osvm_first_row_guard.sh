#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

OSVM_CORE_FILE="lang/src/runtime/substrate/osvm/osvm_core_box.hako"
VALUE_REPR_CORE_FILE="lang/src/runtime/substrate/value_repr/current_lane_box.hako"
HOSTBRIDGE_FILE="lang/c-abi/include/hako_hostbridge.h"
KERNEL_SHIM_FILE="lang/c-abi/shims/hako_kernel.c"

echo "[k2-wide-osvm-first-row] running narrow OSVM first-widening acceptance pack"

echo "[k2-wide-osvm-first-row] --- substrate/abi route lock ---"
rg -F -q 'using selfhost.runtime.substrate.value_repr.current_lane_box as CurrentLaneBox' "$OSVM_CORE_FILE"
rg -F -q 'static box CurrentLaneBox' "$VALUE_REPR_CORE_FILE"
rg -F -q 'is_usize_i64(value)' "$VALUE_REPR_CORE_FILE"
if rg -F -q '_is_current_lane_usize' "$OSVM_CORE_FILE"; then
  echo "[k2-wide-osvm-first-row] stale local current-lane usize helper returned" >&2
  exit 1
fi
rg -F -q 'page_size_i64()' "$OSVM_CORE_FILE"
rg -F -q 'reserve_bytes_i64(len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'commit_bytes_i64(base, len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'decommit_bytes_i64(base, len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'CurrentLaneBox.is_usize_i64(len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'externcall "hako_osvm_page_size_i64"()' "$OSVM_CORE_FILE"
rg -F -q 'externcall "hako_osvm_reserve_bytes_i64"(len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'externcall "hako_osvm_commit_bytes_i64"(base, len_bytes)' "$OSVM_CORE_FILE"
rg -F -q 'externcall "hako_osvm_decommit_bytes_i64"(base, len_bytes)' "$OSVM_CORE_FILE"
rg -F -q '[vm/adapter/osvm:page_size_i64]' "$OSVM_CORE_FILE"
rg -F -q '[vm/adapter/osvm:reserve_bytes_i64]' "$OSVM_CORE_FILE"
rg -F -q '[vm/adapter/osvm:commit_bytes_i64]' "$OSVM_CORE_FILE"
rg -F -q '[vm/adapter/osvm:decommit_bytes_i64]' "$OSVM_CORE_FILE"
rg -F -q 'hako_osvm_page_size_i64(void);' "$HOSTBRIDGE_FILE"
rg -F -q 'hako_osvm_reserve_bytes_i64(int64_t len_bytes);' "$HOSTBRIDGE_FILE"
rg -F -q 'hako_osvm_commit_bytes_i64(int64_t base, int64_t len_bytes);' "$HOSTBRIDGE_FILE"
rg -F -q 'hako_osvm_decommit_bytes_i64(int64_t base, int64_t len_bytes);' "$HOSTBRIDGE_FILE"
rg -F -q 'int64_t hako_osvm_page_size_i64(void) {' "$KERNEL_SHIM_FILE"
rg -F -q 'int64_t hako_osvm_reserve_bytes_i64(int64_t len_bytes) {' "$KERNEL_SHIM_FILE"
rg -F -q 'int64_t hako_osvm_commit_bytes_i64(int64_t base, int64_t len_bytes) {' "$KERNEL_SHIM_FILE"
rg -F -q 'int64_t hako_osvm_decommit_bytes_i64(int64_t base, int64_t len_bytes) {' "$KERNEL_SHIM_FILE"

echo "[k2-wide-osvm-first-row] ok"
