#!/bin/bash
# test_runner.sh - 中核実行器（強制使用）
# スモークテストv2の核心ライブラリ

# set -eは使わない（個々のテストが失敗しても全体を続行するため）
set -uo pipefail

# ルート/バイナリ検出（CWDに依存しない実行を保証）
# HAKO_* is the preferred smoke-facing spelling. NYASH_* remains a compatibility
# bridge because many runtime/env readers still consume the historical names.
if [ -n "${HAKO_ROOT:-}" ] && [ -z "${NYASH_ROOT:-}" ]; then
  export NYASH_ROOT="$HAKO_ROOT"
fi
if [ -z "${NYASH_ROOT:-}" ]; then
  export NYASH_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
fi
export HAKO_ROOT="${HAKO_ROOT:-$NYASH_ROOT}"

# Source centralized environment configuration (SSOT)
LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -f "$LIB_DIR/env.sh" ]; then
  source "$LIB_DIR/env.sh"
fi
# Prefer Hakorune binary if it exists; fallback to legacy nyash only as a named
# compatibility path.
if [ -n "${HAKO_BIN:-}" ] && [ -z "${NYASH_BIN:-}" ]; then
  export NYASH_BIN="$HAKO_BIN"
fi
HAKORUNE_BIN_PATH="${HAKORUNE_BIN:-$NYASH_ROOT/target/release/hakorune}"
LEGACY_NYASH_BIN_PATH="$NYASH_ROOT/target/release/nyash"
if [ -z "${NYASH_BIN:-}" ]; then
  if [ -x "$HAKORUNE_BIN_PATH" ]; then
    export NYASH_BIN="$HAKORUNE_BIN_PATH"
  elif [ -x "$LEGACY_NYASH_BIN_PATH" ]; then
    export NYASH_BIN="$LEGACY_NYASH_BIN_PATH"
  else
    export NYASH_BIN="$HAKORUNE_BIN_PATH"
  fi
fi
export HAKO_BIN="${HAKO_BIN:-$NYASH_BIN}"

# Stage-3 is default: prefer feature flag instead of legacy parser envs.
export NYASH_FEATURES="${NYASH_FEATURES:-stage3}"

# Debug convenience: HAKO_DEBUG=1 enables execution trace and log passthrough
if [ "${HAKO_DEBUG:-0}" = "1" ]; then
  export HAKO_TRACE_EXECUTION=1
  export HAKO_VERIFY_SHOW_LOGS=1
fi

# Tag silence toggle (default: silent=1)
# - HAKO_SILENT_TAGS=1 → filter noisy tag lines (default)
# - HAKO_SILENT_TAGS=0 → show raw logs (no filtering)
export HAKO_SILENT_TAGS="${HAKO_SILENT_TAGS:-1}"

# グローバル変数
export SMOKES_START_TIME=$(date +%s.%N)
export SMOKES_TEST_COUNT=0
export SMOKES_PASS_COUNT=0
export SMOKES_FAIL_COUNT=0
export SMOKES_INCLUDE_SKIP_COUNT=0
declare -a SMOKES_INCLUDE_SKIP_LIST=()

# 色定義（重複回避）
if [ -z "${RED:-}" ]; then
    readonly RED='\033[0;31m'
    readonly GREEN='\033[0;32m'
    readonly YELLOW='\033[1;33m'
    readonly BLUE='\033[0;34m'
    readonly NC='\033[0m' # No Color
fi

# ログ関数
log_info() {
    echo -e "${BLUE}[INFO]${NC} $*" >&2
}

log_success() {
    echo -e "${GREEN}[PASS]${NC} $*" >&2
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $*" >&2
}

log_error() {
    echo -e "${RED}[FAIL]${NC} $*" >&2
}

# 共通ノイズフィルタ（VM実行時の出力整形）
  filter_noise() {
    # Show raw logs (no filtering) to allow call traces / diagnostics
    if [ "${HAKO_SHOW_CALL_LOGS:-0}" = "1" ] || [ "${HAKO_SILENT_TAGS}" = "0" ]; then
      cat
      return
    fi
    # プラグイン初期化やメタログ、動的ローダの案内等を除去
    grep -v "^\[UnifiedBoxRegistry\]" \
      | grep -v "^\[FileBox\]" \
      | grep -v "^\[provider-registry\]" \
      | grep -v "^\[INFO\] \[provider-registry\]" \
      | grep -v "^\[provider/select:" \
      | grep -v "^\[INFO\] \[provider/select:" \
      | grep -v "^\[provider/trace\]" \
      | grep -v "^\[deprecate/env\]" \
      | grep -v "^\[WARN\] \[deprecate/env\]" \
      | grep -v "^\[plugin/missing\]" \
      | grep -v "^\[plugin/hint\]" \
      | grep -v "^\[plugins\]" \
      | grep -v "^\[WARN\] \[plugin/init\]" \
      | grep -v "^\[INFO\] \[plugin/init\]" \
      | grep -v "^Net plugin:" \
      | grep -v "^\[.*\] Plugin" \
      | grep -v "Using builtin StringBox" \
      | grep -v "Using builtin ArrayBox" \
      | grep -v "Using builtin MapBox" \
      | grep -v "^\[using\]" \
      | grep -v "^\[using/resolve\]" \
      | grep -v "^\[using/text-merge\]" \
      | grep -v "^\\[trace:" \
      | grep -v "^\\[plan/freeze:" \
      | grep -v "^\\[lower_static_method_as_function\\]" \
      | grep -v "^\\[lower_method_as_function\\]" \
      | grep -v "^\\[macro\\]\\[test\\]\\[args\\]" \
      | grep -v "^\\[phase[0-9]" \
      | grep -v "^\\[cf_loop/joinir" \
      | grep -v "^\\[joinir/" \
      | grep -v "^\\[flowbox/adopt " \
      | grep -v "^\\[flowbox/freeze " \
      | grep -v "^\\[DEBUG-[0-9]" \
      | grep -v "^\\[pattern[0-9]" \
      | grep -v "^\\[method_call_lowerer\\]" \
      | grep -v "^\\[loop_" \
      | grep -v "^\\[build_static_main_box\\]" \
      | grep -v "^\\[cond_promoter\\]" \
      | grep -v "^\[builder\]" \
      | grep -v "^\\[vm-trace\\]" \
      | grep -v "^\\[DEBUG/" \
      | grep -v "^\\[ssa-undef-debug\\]" \
      | grep -v '^\[PluginBoxFactory\]' \
      | grep -v '^\[plugin/init\]' \
      | grep -v '^\[using.dylib/autoload\]' \
      | grep -v "^\[vm\] Stage-3" \
      | grep -v "^\[DEBUG\]" \
      | grep -v '^\{"ev":' \
      | grep -v '^\[warn\]' \
      | grep -v '^\[error\]' \
      | grep -v '^RC: ' \
      | grep -v '^\[mirbuilder/normalize:' \
      | grep -v '^\[warn\] dev fallback: user instance BoxCall' \
      | sed -E 's/^❌ VM fallback error: *//' \
      | sed -E 's/^\\[ERROR\\].*VM error: /VM error: /' \
      | grep -v '^\[warn\] dev verify: NewBox ' \
      | grep -v '^\[WARN\] \[warn\] dev verify: NewBox ' \
      | grep -v '^\[warn\] dev verify: NewBox→birth invariant warnings:' \
      | grep -v '^\[WARN\] \[warn\] dev verify: NewBox→birth invariant warnings:' \
      | grep -v '^\[ny-compiler\]' \
      | grep -v '^\[using/cache\]' \
      | grep -v "plugins/nyash-array-plugin" \
      | grep -v "plugins/nyash-map-plugin" \
      | grep -v "Phase 15.5: Everything is Plugin" \
      | grep -v "cargo build -p nyash-string-plugin" \
      | grep -v "^\[plugin-loader\] backend=" \
      | grep -v "^\[INFO\] \[plugin-loader\] backend=" \
      | grep -v "^\[INFO\] \[runtime/exec-path\]" \
      | grep -v "^\[using\] ctx:" \
      | grep -v "^🔌 plugin host initialized" \
      | grep -v "^✅ plugin host fully configured" \
      | grep -v "Failed to load nyash.toml - plugins disabled" \
      | grep -v "^⚠️ Failed to load plugin config (hako.toml/nyash.toml) - plugins disabled" \
      | grep -v "^🚀 Nyash VM Backend - Executing file:" \
      | grep -v "^🚀 Hakorune VM Backend - Executing file:" \
      | grep -v "^[[]ControlForm::"
}

# 環境チェック（必須）
require_env() {
    local required_tools=("cargo" "grep" "jq")
    local missing_tools=()

    for tool in "${required_tools[@]}"; do
        if ! command -v "$tool" &> /dev/null; then
            missing_tools+=("$tool")
        fi
    done

    if [ ${#missing_tools[@]} -ne 0 ]; then
        log_error "Required tools missing: ${missing_tools[*]}"
        log_error "Please install missing tools and try again"
        return 1
    fi

    # Hakorune executable check. NYASH_BIN remains a compatibility alias.
    if [ ! -f "$NYASH_BIN" ]; then
        log_error "Hakorune executable not found at $HAKO_BIN (compat NYASH_BIN=$NYASH_BIN)"
        log_error "Please run 'cargo build --release' first (in $HAKO_ROOT)"
        return 1
    fi

    log_info "Environment check passed"
    return 0
}

# プラグイン整合性チェック（必須）
preflight_plugins() {
    # プラグインマネージャーが存在する場合は実行
    if [ -f "$(dirname "${BASH_SOURCE[0]}")/plugin_manager.sh" ]; then
        source "$(dirname "${BASH_SOURCE[0]}")/plugin_manager.sh"
        check_plugin_integrity || return 1
    else
        log_warn "Plugin manager not found, skipping plugin checks"
    fi

    return 0
}

# テスト実行関数
run_test() {
    local test_name="$1"
    local test_func="$2"

    ((SMOKES_TEST_COUNT++))
    local start_time=$(date +%s.%N)

    log_info "Running test: $test_name"

    if $test_func; then
        local end_time=$(date +%s.%N)
        local duration=$(echo "$end_time - $start_time" | bc -l)
        if [[ "$duration" == -* ]]; then
            duration=0
        fi
        log_success "$test_name (${duration}s)"
        ((SMOKES_PASS_COUNT++))
        return 0
    else
        local end_time=$(date +%s.%N)
        local duration=$(echo "$end_time - $start_time" | bc -l)
        if [[ "$duration" == -* ]]; then
            duration=0
        fi
        log_error "$test_name (${duration}s)"
        ((SMOKES_FAIL_COUNT++))
        return 1
    fi
}

# Build source fixtures through the closed EXE route and return the program status.
run_smoke_exe() (
    local source="$1" work rc=0
    shift
    local timeout_secs="${RUN_TIMEOUT_SECS:-10}"
    local -a cli_args=() run_args=()
    work="$(mktemp -d)" || return $?
    trap 'rm -rf "$work"' EXIT

    if [ "$source" = "-c" ]; then
        source="$work/main.hako"
        printf '%s\n' "$1" >"$source"
        shift
    fi
    if [[ "${NYASH_PREINCLUDE:-0}" == 1 || "${HAKO_PREINCLUDE:-0}" == 1 ]]; then
        bash "$NYASH_ROOT/tools/dev/hako_preinclude.sh" "$source" "$work/preincluded.hako" || return $?
        source="$work/preincluded.hako"
    fi
    if [ "${SMOKES_USE_DEV:-0}" = 1 ]; then
        cli_args+=(--dev)
    fi
    while [ "$#" -gt 0 ]; do
        if [ "$1" = "--" ]; then
            shift
            run_args=("$@")
            break
        fi
        cli_args+=("$1")
        shift
    done

    if timeout "$timeout_secs" "$NYASH_BIN" --backend mir --verify \
        --emit-exe "$work/program" --emit-exe-nyrt "${NYASH_EMIT_EXE_NYRT:-$NYASH_ROOT/target/release}" \
        "${cli_args[@]}" "$source" >"$work/build.log" 2>&1; then
        NYASH_NYRT_SILENT_RESULT=1 timeout "$timeout_secs" "$work/program" "${run_args[@]}" >"$work/run.log" 2>&1 || rc=$?
        filter_noise <"$work/run.log" || true
        return "$rc"
    else
        rc=$?
        cat "$work/build.log"
        return "$rc"
    fi
)

# Split helper groups (loaded from the same directory)
source "$LIB_DIR/test_runner_builder_helpers.sh"
source "$LIB_DIR/test_runner_stdout_core_helpers.sh"
source "$LIB_DIR/test_runner_stdout_helpers.sh"
source "$LIB_DIR/test_runner_llvm_helpers.sh"

# シンプルテスト補助（スクリプト互換）
test_pass() { log_success "$1"; return 0; }
test_fail() { log_error "$1 ${2:-}"; return 1; }

expect_plan_freeze() {
    local test_name="$1"
    local output="$2"
    local exit_code="$3"
    local tag="${4:-[plan/freeze:]}"

    if [ "$exit_code" -eq 0 ]; then
        echo "[FAIL] Expected plan freeze error, got exit 0"
        echo "[INFO] Output:"
        echo "$output" | tail -n 40 || true
        test_fail "$test_name: Unexpected success"
        return 1
    fi

    if echo "$output" | grep -Fq "${tag%]}"; then
        test_pass "$test_name: plan freeze detected"
        return 0
    fi

    echo "[FAIL] Expected plan freeze tag in output"
    echo "[INFO] Exit code: $exit_code"
    echo "[INFO] Output:"
    echo "$output" | tail -n 60 || true
    test_fail "$test_name: Missing plan freeze tag"
    return 1
}

expect_joinir_contract_freeze() {
    local test_name="$1"
    local output="$2"
    local exit_code="$3"
    local tag="$4"

    if [ "$exit_code" -eq 0 ]; then
        echo "[FAIL] Expected JoinIR contract freeze error, got exit 0"
        echo "[INFO] Output:"
        echo "$output" | tail -n 40 || true
        test_fail "$test_name: Unexpected success"
        return 1
    fi

    if echo "$output" | grep -Fq "$tag"; then
        test_pass "$test_name: joinir contract freeze detected"
        return 0
    fi

    echo "[FAIL] Expected joinir contract freeze tag in output"
    echo "[INFO] Exit code: $exit_code"
    echo "[INFO] Output:"
    echo "$output" | tail -n 60 || true
    test_fail "$test_name: Missing joinir contract freeze tag"
    return 1
}
test_skip() { log_warn "SKIP $1 ${2:-}"; return 0; }

# 出力比較ヘルパー
compare_outputs() {
    local expected="$1"
    local actual="$2"
    local test_name="$3"

    if [ "$expected" = "$actual" ]; then
        return 0
    else
        log_error "$test_name output mismatch:"
        log_error "  Expected: $expected"
        log_error "  Actual:   $actual"
        return 1
    fi
}

# 結果サマリー出力
print_summary() {
    local end_time=$(date +%s.%N)
    local total_duration=$(echo "$end_time - $SMOKES_START_TIME" | bc -l)

    echo ""
    echo "==============================================="
    echo "Smoke Test Summary"
    echo "==============================================="
    echo "Total tests:  $SMOKES_TEST_COUNT"
    echo "Passed:       $SMOKES_PASS_COUNT"
    echo "Failed:       $SMOKES_FAIL_COUNT"
    echo "Duration:     ${total_duration}s"
    echo ""

    if [ "${SMOKES_INCLUDE_SKIP_COUNT:-0}" -gt 0 ]; then
        echo "Include SKIPs: $SMOKES_INCLUDE_SKIP_COUNT"
        for entry in "${SMOKES_INCLUDE_SKIP_LIST[@]}"; do
            echo "  - $entry"
        done
        echo ""
    fi

    if [ $SMOKES_FAIL_COUNT -eq 0 ]; then
        log_success "All tests passed! ✨"
        return 0
    else
        log_error "$SMOKES_FAIL_COUNT test(s) failed"
        return 1
    fi
}

# JSON出力関数
output_json() {
    local profile="${1:-unknown}"
    local end_time=$(date +%s.%N)
    local total_duration=$(echo "$end_time - $SMOKES_START_TIME" | bc -l)

    cat << EOF
{
  "profile": "$profile",
  "total": $SMOKES_TEST_COUNT,
  "passed": $SMOKES_PASS_COUNT,
  "failed": $SMOKES_FAIL_COUNT,
  "duration": $total_duration,
  "timestamp": "$(date -Iseconds)",
  "success": $([ $SMOKES_FAIL_COUNT -eq 0 ] && echo "true" || echo "false")
}
EOF
}

# JUnit XML出力関数
output_junit() {
    local profile="${1:-unknown}"
    local end_time=$(date +%s.%N)
    local total_duration=$(echo "$end_time - $SMOKES_START_TIME" | bc -l)

    cat << EOF
<?xml version="1.0" encoding="UTF-8"?>
<testsuite name="smokes_$profile" tests="$SMOKES_TEST_COUNT" failures="$SMOKES_FAIL_COUNT" time="$total_duration">
  <!-- Individual test cases would be added by specific test scripts -->
</testsuite>
EOF
}

# v1 JSON 正規化（オブジェクトキー順序ソート、配列順は保持）→ SHA256 ハッシュ
v1_normalized_hash() {
    local json_path="$1"
    if [ ! -f "$json_path" ]; then
        echo "[FAIL] v1_normalized_hash: json not found: $json_path" >&2
        return 2
    fi
    if ! command -v jq >/dev/null 2>&1; then
        echo "[FAIL] v1_normalized_hash: jq required" >&2
        return 2
    fi
    # Extract JSON object line defensively (strip any leading noise like 'RC: N' or logs)
    # Extract JSON object block from first '{' to EOF (handles pretty JSON)
    local raw_json
    raw_json=$(awk 'BEGIN{on=0} { if(on){print} else if($0 ~ /^[[:space:]]*\{/){ on=1; print } }' "$json_path")
    if [ -z "$raw_json" ]; then
        return 1
    fi
    local canon
    canon=$(printf '%s' "$raw_json" | jq -S -c .) || return 1
    printf "%s" "$canon" | sha256sum | awk '{print $1}'
}

# 2つの v1 JSON ファイルの正規化ハッシュを比較（等しければ0）
compare_v1_hash() {
    local a="$1"; local b="$2"
    local ha hb
    ha=$(v1_normalized_hash "$a" || true)
    hb=$(v1_normalized_hash "$b" || true)
    if [ -z "$ha" ] || [ -z "$hb" ]; then
        return 2
    fi
    [ "$ha" = "$hb" ]
}
# ============================================================================
# Helper: require_joinir_dev
# ============================================================================
# Sets dev-only environment variables for JoinIR normalized shadow testing.
# Must be called BEFORE build/run operations if the fixture requires dev-only features.
#
# Usage:
#   require_joinir_dev
#
require_joinir_dev() {
  # JoinIR dev mode now controlled by env.sh (SSOT)
  # Verify it's enabled (should be default=1 from env.sh)
  if [ "${NYASH_JOINIR_DEV:-0}" != "1" ]; then
    export NYASH_JOINIR_DEV=1
  fi
  if [ "${HAKO_JOINIR_STRICT:-0}" != "1" ]; then
    export HAKO_JOINIR_STRICT=1
  fi
  echo "[INFO] JoinIR dev mode enabled (NYASH_JOINIR_DEV=1, HAKO_JOINIR_STRICT=1)"
}

# Dev profile helpers (centralize bring-up toggles for MirBuilder)
# Usage: call enable_mirbuilder_dev_env in canaries that need it.
enable_mirbuilder_dev_env() {
    # Avoid ny-compiler inline path during VM bring-up
    # Allow FileBox provider fallback (dev only)
    export NYASH_FAIL_FAST=${NYASH_FAIL_FAST:-0}
    # Using system already configured by env.sh (SSOT), but ensure enabled
    export NYASH_ENABLE_USING="${NYASH_ENABLE_USING:-1}"
    export HAKO_ENABLE_USING="${HAKO_ENABLE_USING:-1}"
    # File-based using also from env.sh, but ensure enabled for dev
    export NYASH_ALLOW_USING_FILE="${NYASH_ALLOW_USING_FILE:-1}"
    export HAKO_ALLOW_USING_FILE="${HAKO_ALLOW_USING_FILE:-1}"
    # Optional: preinclude heavy using segments for legacy/prelude-heavy paths (default OFF)
    if [ "${SMOKES_DEV_PREINCLUDE:-0}" = "1" ]; then
        export HAKO_PREINCLUDE=1
    fi
    # Optional: enable JsonFrag Normalizer for builder/min paths (default OFF)
    # Use only in targeted canaries; keep OFF for general runs
    if [ "${SMOKES_DEV_NORMALIZE:-0}" = "1" ]; then
        export HAKO_MIR_BUILDER_JSONFRAG_NORMALIZE=1
    fi
    # Profile-based injection example (commented; enable when needed):
    # if [ "${SMOKES_ENABLE_NORMALIZE_FOR_QUICK:-0}" = "1" ] && [ "${SMOKES_CURRENT_PROFILE:-}" = "quick" ]; then
    #     export HAKO_MIR_BUILDER_JSONFRAG_NORMALIZE=1
    #     export HAKO_MIR_BUILDER_NORMALIZE_TAG=1   # optional: show tags in logs for diagnostics
    # fi
}

# LLVM backend availability check (SSOT)
# Phase 287 P4: Consolidate LLVM detection logic (Task 3)
# Returns: 0 if LLVM backend is available, 1 otherwise
can_run_llvm() {
    # Primary check: version string advertises features
    if "$NYASH_BIN" --version 2>/dev/null | grep -q "features.*llvm"; then
        return 0
    fi
    # Fallback check: binary contains LLVM route symbols.
    # Avoid `strings | grep -q` under `pipefail`, because grep's early success
    # can SIGPIPE `strings` and turn a true-positive into exit 141.
    if grep -a -E -q 'ny-llvmc|NYASH_LLVM_USE_HARNESS' "$NYASH_BIN" 2>/dev/null; then
        return 0
    fi
    return 1
}

# Dev profile helpers (EXE/AOT bring-up)
# Sets environment defaults for LLVM crate backend and EXE link paths.
# Usage: call enable_exe_dev_env in EXE canaries.
enable_exe_dev_env() {
    # LLVM backend already configured by env.sh (SSOT), fallback to crate
    export NYASH_LLVM_BACKEND="${NYASH_LLVM_BACKEND:-crate}"
    # Tool locations (override when cross). Both are named, so a NYASH_BIN
    # that is not the release one still uses the release tools.
    export NYASH_NY_LLVM_COMPILER="${NYASH_NY_LLVM_COMPILER:-$NYASH_ROOT/target/release/ny-llvmc}"
    export HAKO_AOT_FFI_LIB="${HAKO_AOT_FFI_LIB:-$NYASH_ROOT/target/release/libhako_llvmc_ffi.so}"
    # The NyRT (kernel) runtime directory is passed to each EXE link as an
    # argument (--emit-exe-nyrt / --nyrt), not through the environment.
    # Verification toggles from env.sh (SSOT)
    export NYASH_LLVM_VERIFY="${NYASH_LLVM_VERIFY:-0}"
    export NYASH_LLVM_VERIFY_IR="${NYASH_LLVM_VERIFY_IR:-0}"
}
