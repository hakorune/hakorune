#!/usr/bin/env bash

# Shared helpers for bench_compare scripts.
# Keep timing/preflight behavior consistent across bench lanes.

perf_time_ms() {
  date +%s%3N
}

perf_measure_cmd_ms() {
  local cmd=("$@")
  local t1 t2 dt
  t1=$(perf_time_ms)
  "${cmd[@]}" >/dev/null 2>&1 || true
  t2=$(perf_time_ms)
  dt=$((t2 - t1))
  echo "$dt"
}

perf_median_ms() {
  awk 'NF{print $1}' | sort -n | awk ' { a[NR]=$1 } END { if (NR==0) {print 0; exit} n=int((NR+1)/2); print a[n] }'
}

perf_collect_series() {
  local warmup=$1
  shift
  local repeat=$1
  shift
  local -a cmd=("$@")
  for _ in $(seq 1 "${warmup}"); do
    perf_measure_cmd_ms "${cmd[@]}" >/dev/null || true
  done
  for _ in $(seq 1 "${repeat}"); do
    perf_measure_cmd_ms "${cmd[@]}"
  done
}
