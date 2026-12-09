#!/usr/bin/env bash

perf_require_bool_01() {
  local key="${1:-}"
  local value="${2:-}"
  if [[ "${value}" != "0" && "${value}" != "1" ]]; then
    echo "[error] ${key} must be 0|1: got '${value}'" >&2
    return 2
  fi
  return 0
}

perf_resolve_bool_01_env() {
  local key="${1:-}"
  local default_value="${2:-0}"
  local value=""
  if [[ -z "${key}" ]]; then
    echo "[error] perf_resolve_bool_01_env requires env key" >&2
    return 2
  fi
  if ! perf_require_bool_01 "default(${key})" "${default_value}"; then
    return 2
  fi
  value="${!key:-$default_value}"
  if ! perf_require_bool_01 "${key}" "${value}"; then
    return 2
  fi
  printf '%s\n' "${value}"
}

perf_require_uint_env_value() {
  local key="${1:-}"
  local value="${2:-}"
  if ! [[ "${value}" =~ ^[0-9]+$ ]]; then
    echo "[error] ${key} must be numeric seconds: got '${value}'" >&2
    return 2
  fi
  return 0
}

perf_resolve_uint_env() {
  local key="${1:-}"
  local default_value="${2:-0}"
  local value=""
  if [[ -z "${key}" ]]; then
    echo "[error] perf_resolve_uint_env requires env key" >&2
    return 2
  fi
  if ! perf_require_uint_env_value "default(${key})" "${default_value}"; then
    return 2
  fi
  value="${!key:-$default_value}"
  if ! perf_require_uint_env_value "${key}" "${value}"; then
    return 2
  fi
  printf '%s\n' "${value}"
}

perf_resolve_aot_timeout_sec() {
  perf_resolve_uint_env "PERF_AOT_TIMEOUT_SEC" "20"
}

perf_resolve_aot_auto_safepoint() {
  # Perf-lane SSOT:
  # 1) PERF_AOT_AUTO_SAFEPOINT explicit
  # 2) NYASH_LLVM_AUTO_SAFEPOINT fallback (compat)
  # 3) default 0 for bench4 AOT comparability
  local value=""
  local source="PERF_AOT_AUTO_SAFEPOINT"

  if [[ -n "${PERF_AOT_AUTO_SAFEPOINT:-}" ]]; then
    value="${PERF_AOT_AUTO_SAFEPOINT}"
    source="PERF_AOT_AUTO_SAFEPOINT"
  elif [[ -n "${NYASH_LLVM_AUTO_SAFEPOINT:-}" ]]; then
    value="${NYASH_LLVM_AUTO_SAFEPOINT}"
    source="NYASH_LLVM_AUTO_SAFEPOINT"
  else
    value="0"
    source="default"
  fi

  if ! perf_require_bool_01 "${source}" "${value}"; then
    return 2
  fi
  printf '%s\n' "${value}"
}
