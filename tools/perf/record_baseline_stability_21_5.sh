#!/usr/bin/env bash
set -euo pipefail

# record_baseline_stability_21_5.sh
# Run baseline recorder multiple rounds and print drift summary.
#
# Usage:
#   tools/perf/record_baseline_stability_21_5.sh [rounds] [warmup] [repeat]
# Env:
#   PERF_STABILITY_KEYS="box_create_destroy_small method_call_only_small"
#   PERF_STABILITY_INCLUDE_MEDIUM=1   append numeric_mixed_medium
#   PERF_STABILITY_WRITE_BASELINE=1   write guard baseline json
#   PERF_STABILITY_BASELINE_OUT=...   default: benchmarks/baselines/phase21_5_perf_guard.latest.json
#   PERF_STABILITY_KEEP=1  keep temp output directory
#   PERF_SUBTRACT_STARTUP=1

ROUNDS=${1:-3}
WARMUP=${2:-1}
REPEAT=${3:-3}
KEYS=${PERF_STABILITY_KEYS:-"box_create_destroy_small method_call_only_small"}
INCLUDE_MEDIUM=${PERF_STABILITY_INCLUDE_MEDIUM:-0}
WRITE_BASELINE=${PERF_STABILITY_WRITE_BASELINE:-0}

ROOT_DIR=$(cd "$(dirname "$0")/../.." && pwd)
RECORDER="${ROOT_DIR}/tools/perf/record_baselines.sh"
REPORTER="${ROOT_DIR}/tools/perf/lib/stability_report.py"
BASELINE_OUT="${PERF_STABILITY_BASELINE_OUT:-${ROOT_DIR}/benchmarks/baselines/phase21_5_perf_guard.latest.json}"
OUT_DIR=$(mktemp -d /tmp/perf_stability_21_5.XXXXXX)

cleanup() {
  if [[ "${PERF_STABILITY_KEEP:-0}" == "1" ]]; then
    echo "[stability] keep out dir: ${OUT_DIR}" >&2
  else
    rm -rf "${OUT_DIR}" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

if [[ ! -x "${RECORDER}" ]]; then
  echo "[error] recorder not executable: ${RECORDER}" >&2
  exit 2
fi
if [[ ! -f "${REPORTER}" ]]; then
  echo "[error] stability reporter missing: ${REPORTER}" >&2
  exit 2
fi
if [[ "${INCLUDE_MEDIUM}" == "1" ]]; then
  case " ${KEYS} " in
    *" numeric_mixed_medium "*) ;;
    *) KEYS="${KEYS} numeric_mixed_medium" ;;
  esac
fi

echo "[stability] rounds=${ROUNDS} warmup=${WARMUP} repeat=${REPEAT} keys=${KEYS}"
for r in $(seq 1 "${ROUNDS}"); do
  echo "[stability] round=${r}/${ROUNDS}"
  for key in ${KEYS}; do
    PERF_BASELINE_OUT_DIR="${OUT_DIR}" bash "${RECORDER}" "${key}" "${WARMUP}" "${REPEAT}" >/dev/null
  done
done

python3 "${REPORTER}" "${OUT_DIR}" "${WRITE_BASELINE}" "${BASELINE_OUT}" "${ROUNDS}" "${WARMUP}" "${REPEAT}"
