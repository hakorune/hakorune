#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

GC_CORE_FILE="lang/src/runtime/substrate/gc/gc_core_box.hako"

echo "[k2-wide-gc-first-row] running narrow GC first-row acceptance pack"

echo "[k2-wide-gc-first-row] --- substrate route lock ---"
rg -F -q 'write_barrier_i64(handle_or_ptr)' "$GC_CORE_FILE"
rg -F -q 'externcall "nyash.gc.barrier_write"(handle_or_ptr)' "$GC_CORE_FILE"
rg -F -q '[vm/adapter/gc:write_barrier_i64]' "$GC_CORE_FILE"

echo "[k2-wide-gc-first-row] ok"
