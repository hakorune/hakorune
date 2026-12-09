#!/bin/bash
# vm_hako_caps_common.sh - shared helpers for vm-hako capability smokes

set -euo pipefail

vm_hako_caps_timeout_profile() {
    local run_timeout_secs="$1"
    shift
    timeout "$run_timeout_secs" env \
        NYASH_JOINIR_DEV="${VM_HAKO_CAPS_NYASH_JOINIR_DEV:-0}" \
        HAKO_JOINIR_STRICT="${VM_HAKO_CAPS_HAKO_JOINIR_STRICT:-0}" \
        NYASH_USE_NY_COMPILER="${VM_HAKO_CAPS_NYASH_USE_NY_COMPILER:-0}" \
        "$@"
}

vm_hako_caps_require_fixture() {
    local smoke_name="$1"
    local input="$2"
    if [ ! -f "$input" ]; then
        test_fail "$smoke_name: fixture missing: $input"
        return 1
    fi
    return 0
}

vm_hako_caps_emit_mir_or_fail() {
    local smoke_name="$1"
    local run_timeout_secs="$2"
    local tmp_mir="$3"
    local input="$4"
    shift 4

    local mir_out
    local mir_rc
    set +e
    # Keep optimizer ON for emit preflight:
    # `--no-optimize` can produce dominance-invalid MIR on APP-1 and trip
    # direct-verify before vm-hako capability checks run.
    mir_out=$(vm_hako_caps_timeout_profile "$run_timeout_secs" \
            env \
            NYASH_MIR_UNIFIED_CALL=0 \
            NYASH_JSON_SCHEMA_V1=0 \
            "$NYASH_BIN" --emit-mir-json "$tmp_mir" "$input" "$@" 2>&1)
    mir_rc=$?
    set -e

    if [ "$mir_rc" -eq 124 ]; then
        test_fail "$smoke_name: emit-mir timed out (>${run_timeout_secs}s)"
        return 1
    fi
    if [ "$mir_rc" -ne 0 ]; then
        echo "$mir_out" | tail -n 80 || true
        test_fail "$smoke_name: emit-mir failed (rc=$mir_rc)"
        return 1
    fi

    VM_HAKO_CAPS_MIR_OUT="$mir_out"
    return 0
}

vm_hako_caps_assert_mir_jq() {
    local smoke_name="$1"
    local tmp_mir="$2"
    local jq_expr="$3"
    local reason="$4"
    if ! jq -e "$jq_expr" "$tmp_mir" >/dev/null 2>&1; then
        test_fail "$smoke_name: $reason"
        return 1
    fi
    return 0
}
