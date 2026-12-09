#!/usr/bin/env bash
# selfhost_exe_stageb.sh — route-selectable emit → ny-llvmc (crate) → EXE
# Purpose: Build a native EXE from a Hakorune .hako source for explicit
# bootstrap/compat work. This is not the selfhost_build.sh mainline facade.
# Usage: tools/selfhost_exe_stageb.sh <input.hako> [-o <out>] [--run]
#
# Emit route (env):
#   HAKORUNE_STAGE1_EMIT_ROUTE=direct  (default MIR-first route)
#     Direct --emit-mir-json route.
#   The legacy stageb-delegate value is rejected.
#
# Prerequisites (one-time setup):
#   cargo build --release -p nyash-llvm-compiler
#   (cd crates/nyash_kernel && cargo build --release)
#   cargo build --release
set -euo pipefail

OUT="a.out"
DO_RUN=0
usage() {
  echo "Usage: $0 <input.hako> [-o <out>] [--run]" >&2
}

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  usage
  exit 0
fi

if [[ $# -lt 1 ]]; then
  usage
  exit 2
fi

INPUT=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    -o) OUT="$2"; shift 2 ;;
    --run) DO_RUN=1; shift ;;
    *) INPUT="$1"; shift ;;
  esac
done
if [[ ! -f "$INPUT" ]]; then
  echo "error: input not found: $INPUT" >&2
  exit 2
fi

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
EMIT_ROUTE="${HAKORUNE_STAGE1_EMIT_ROUTE:-direct}"

TMP_JSON="$(mktemp --suffix .json)"
TMP_FILES=("$TMP_JSON")
cleanup_tmp() { rm -f "${TMP_FILES[@]}" 2>/dev/null || true; }
trap cleanup_tmp EXIT

resolve_hakorune_bin() {
  local hakorune_bin="$ROOT_DIR/target/release/hakorune"
  local legacy_nyash_bin="$ROOT_DIR/target/release/nyash"
  if [[ -z "${NYASH_BIN:-}" ]]; then
    if [[ -x "$hakorune_bin" ]]; then
      NYASH_BIN="$hakorune_bin"
    else
      NYASH_BIN="$legacy_nyash_bin"
    fi
  fi
  if [[ ! -x "$NYASH_BIN" ]]; then
    echo "[emit] error: hakorune binary not found: $NYASH_BIN" >&2
    echo "       compat fallback checked: $legacy_nyash_bin" >&2
    echo "       hint: run cargo build --release --bin hakorune" >&2
    exit 2
  fi
}

emit_mir_direct() {
  local tmp_log timeout_secs
  tmp_log="$(mktemp)"
  TMP_FILES+=("$tmp_log")
  timeout_secs="${HAKORUNE_STAGE1_DIRECT_TIMEOUT_SECS:-120}"
  local -a direct_env=(
    "NYASH_JSON_SCHEMA_V1=${NYASH_JSON_SCHEMA_V1:-1}"
    "NYASH_MIR_UNIFIED_CALL=${NYASH_MIR_UNIFIED_CALL:-1}"
    "NYASH_ENABLE_USING=${NYASH_ENABLE_USING:-1}"
    "HAKO_ENABLE_USING=${HAKO_ENABLE_USING:-1}"
    "NYASH_MACRO_DISABLE=${NYASH_MACRO_DISABLE:-1}"
    "HAKO_MACRO_DISABLE=${HAKO_MACRO_DISABLE:-1}"
  )
  local opt_key
  for opt_key in \
    HAKO_JOINIR_STRICT \
    HAKO_JOINIR_PLANNER_REQUIRED \
    HAKO_STAGEB_FUNC_SCAN \
    HAKO_MIR_BUILDER_FUNCS \
    HAKO_MIR_BUILDER_CALL_RESOLVE
  do
    if [[ "${!opt_key+x}" == "x" ]]; then
      direct_env+=("${opt_key}=${!opt_key}")
    fi
  done

  set +e
  if [[ "$timeout_secs" =~ ^[0-9]+$ ]] && [[ "$timeout_secs" -gt 0 ]]; then
    timeout --preserve-status "${timeout_secs}s" env "${direct_env[@]}" \
      "$NYASH_BIN" --emit-mir-json "$TMP_JSON" "$INPUT" >"$tmp_log" 2>&1
  else
    env "${direct_env[@]}" \
      "$NYASH_BIN" --emit-mir-json "$TMP_JSON" "$INPUT" >"$tmp_log" 2>&1
  fi
  local emit_rc=$?
  set -e
  if [[ "$emit_rc" -eq 124 || "$emit_rc" -eq 137 || "$emit_rc" -eq 143 ]]; then
    echo "[emit] direct route timed out after ${timeout_secs}s: $INPUT" >&2
    tail -n 80 "$tmp_log" >&2 || true
    return "$emit_rc"
  fi
  if [[ "$emit_rc" -ne 0 ]]; then
    echo "[emit] direct route failed (rc=$emit_rc): $INPUT" >&2
    if grep -Fq "[joinir/freeze]" "$tmp_log" || grep -Fq "[plan/freeze:contract]" "$tmp_log"; then
      echo "       hint: direct route currently compiles merged prelude and may hit JoinIR unsupported loops" >&2
    fi
    tail -n 80 "$tmp_log" >&2 || true
    return "$emit_rc"
  fi

  if [[ ! -s "$TMP_JSON" ]] || ! grep -q '"functions"' "$TMP_JSON"; then
    echo "[emit] direct route produced non-MIR payload: $TMP_JSON" >&2
    tail -n 80 "$tmp_log" >&2 || true
    return 1
  fi

  echo "[emit-route] direct MIR-first (--emit-mir-json)"
  return 0
}

resolve_hakorune_bin

case "$EMIT_ROUTE" in
  stageb-delegate)
    echo "[emit] stageb-delegate is retired; use the direct emit route" >&2
    exit 1
    ;;
  direct)
    emit_mir_direct
    ;;
  *)
    echo "[emit] unknown HAKORUNE_STAGE1_EMIT_ROUTE: $EMIT_ROUTE" >&2
    echo "       allowed: direct" >&2
    exit 2
    ;;
esac

echo "[emit] MIR JSON: $TMP_JSON ($(wc -c < "$TMP_JSON") bytes)"

# 2) Build EXE via crate backend (ny-llvmc)
NYASH_LLVM_BACKEND=crate \
NYASH_NY_LLVM_COMPILER="${NYASH_NY_LLVM_COMPILER:-$ROOT_DIR/target/release/ny-llvmc}" \
NYASH_EMIT_EXE_NYRT="${NYASH_EMIT_EXE_NYRT:-$ROOT_DIR/target/release}" \
  bash "$ROOT_DIR/tools/ny_mir_builder.sh" --in "$TMP_JSON" --emit exe -o "$OUT" --quiet >/dev/null
echo "[link] EXE: $OUT"

if [[ "$DO_RUN" = "1" ]]; then
  set +e
  _silent="${NYASH_NYRT_SILENT_RESULT:-}"
  if [[ -n "$_silent" ]]; then
    "$OUT"
    rc=$?
  else
    NYASH_NYRT_SILENT_RESULT=1 "$OUT"
    rc=$?
  fi
  set -e
  echo "[run] exit=$rc"
fi

exit 0
