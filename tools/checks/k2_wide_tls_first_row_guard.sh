#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

TLS_CORE_FILE="lang/src/runtime/substrate/tls/tls_core_box.hako"

echo "[k2-wide-tls-first-row] running narrow TLS first-row acceptance pack"

echo "[k2-wide-tls-first-row] --- substrate route lock ---"
rg -F -q 'last_error_text_h()' "$TLS_CORE_FILE"
rg -F -q 'last_error_is_ok_i64()' "$TLS_CORE_FILE"
rg -F -q 'last_error_code_i64()' "$TLS_CORE_FILE"
rg -F -q 'externcall "hako_last_error"(0)' "$TLS_CORE_FILE"
rg -F -q 'externcall "nyash.box.from_i8_string"(raw)' "$TLS_CORE_FILE"
rg -F -q '[vm/adapter/tls:last_error_text_h]' "$TLS_CORE_FILE"

echo "[k2-wide-tls-first-row] ok"
