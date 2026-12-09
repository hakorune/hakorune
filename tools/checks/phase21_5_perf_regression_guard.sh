#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
BASELINE_FILE="${PERF_REG_GUARD_BASELINE_FILE:-$ROOT_DIR/benchmarks/baselines/phase21_5_perf_guard.latest.json}"
GUARD_COMMON_LIB="${ROOT_DIR}/tools/checks/lib/guard_common.sh"

WARMUP="${PERF_REG_GUARD_WARMUP:-1}"
REPEAT="${PERF_REG_GUARD_REPEAT:-1}"
AOT_MAX_DEGRADE_PCT="${PERF_REG_GUARD_AOT_MAX_DEGRADE_PCT:-15}"

tag="phase21_5-perf-regression-guard"

if [[ ! -f "$GUARD_COMMON_LIB" ]]; then
  echo "[$tag] ERROR: guard common lib missing: $GUARD_COMMON_LIB" >&2
  exit 2
fi
source "$GUARD_COMMON_LIB"
guard_require_command "$tag" jq
guard_require_command "$tag" awk
source "${ROOT_DIR}/tools/checks/lib/perf_guard_common.sh"

if [[ ! -f "$BASELINE_FILE" ]]; then
  echo "[$tag] ERROR: baseline file missing: $BASELINE_FILE" >&2
  echo "[$tag] hint: seed baseline with:" >&2
  echo "[$tag]   PERF_STABILITY_INCLUDE_MEDIUM=1 PERF_STABILITY_WRITE_BASELINE=1 tools/perf/record_baseline_stability_21_5.sh 2 1 1" >&2
  exit 1
fi

baseline_aot="$(jq -r '.numeric_mixed_medium_ny_aot_ms // 0' "$BASELINE_FILE")"
perf_guard_assert_uint_ge "$tag" "numeric_mixed_medium_ny_aot_ms in baseline" "$baseline_aot" 1

BENCH_OUT="$(
  NYASH_LLVM_SKIP_BUILD="${NYASH_LLVM_SKIP_BUILD:-1}" \
  bash "$ROOT_DIR/tools/perf/bench_compare_c_vs_hako.sh" numeric_mixed_medium "$WARMUP" "$REPEAT" 2>&1
)" || {
  echo "[$tag] ERROR: bench_compare failed" >&2
  echo "$BENCH_OUT" >&2
  exit 1
}

aot_line="$(printf '%s\n' "$BENCH_OUT" | grep -E '\[bench\] name=numeric_mixed_medium \(aot\)' | tail -n 1)"
if [[ -z "$aot_line" ]]; then
  echo "[$tag] ERROR: missing numeric_mixed_medium (aot) line" >&2
  echo "$BENCH_OUT" >&2
  exit 1
fi
if [[ "$aot_line" != *"status=ok"* ]]; then
  echo "[$tag] ERROR: AOT status is not ok" >&2
  echo "$aot_line" >&2
  exit 1
fi
current_aot="$(printf '%s\n' "$aot_line" | sed -n 's/.*ny_aot_ms=\([0-9][0-9]*\).*/\1/p')"
if ! [[ "$current_aot" =~ ^[0-9]+$ ]]; then
  echo "[$tag] ERROR: could not parse current AOT ms from line" >&2
  echo "$aot_line" >&2
  exit 1
fi
perf_guard_assert_uint_ge "$tag" "current AOT ms" "$current_aot" 1



aot_degrade="$(perf_guard_calc_degrade_pct "$baseline_aot" "$current_aot")"

echo "[$tag] baseline_aot_ms=${baseline_aot} current_aot_ms=${current_aot} degrade_pct=${aot_degrade} limit_pct=${AOT_MAX_DEGRADE_PCT}"
perf_guard_assert_max_pct "$tag" "AOT regression exceeded threshold" "$aot_degrade" "$AOT_MAX_DEGRADE_PCT"

echo "[$tag] ok"
