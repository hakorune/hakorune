#!/bin/bash
# phase21_5_perf_bench_env_contract_vm.sh
#
# Contract pin:
# - perf and AOT scripts share environment and executable setup.

set -euo pipefail

SMOKE_NAME="phase21_5_perf_bench_env_contract_vm"

source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

BENCH_ENV="$NYASH_ROOT/tools/perf/lib/bench_env.sh"
BENCH_COMMON="$NYASH_ROOT/tools/perf/lib/bench_compare_common.sh"
BENCH_COMPARE="$NYASH_ROOT/tools/perf/bench_compare_c_vs_hako.sh"
AOT_HELPERS="$NYASH_ROOT/tools/perf/lib/aot_helpers.sh"
MICRO_STAT="$NYASH_ROOT/tools/perf/bench_micro_c_vs_aot_stat.sh"
MICRO_ASM="$NYASH_ROOT/tools/perf/bench_micro_aot_asm.sh"
MICRO_LADDER="$NYASH_ROOT/tools/perf/run_kilo_micro_machine_ladder.sh"

for f in "$BENCH_ENV" "$BENCH_COMMON" "$BENCH_COMPARE" "$AOT_HELPERS" "$MICRO_STAT" "$MICRO_ASM" "$MICRO_LADDER"; do
  if [ ! -f "$f" ]; then
    test_fail "$SMOKE_NAME: missing file: $f"
    exit 2
  fi
done

source "$BENCH_ENV"

if ! grep -q 'source \"${ROOT_DIR}/tools/perf/lib/bench_compare_common.sh\"' "$BENCH_COMPARE"; then
  test_fail "$SMOKE_NAME: bench_compare does not source bench_compare_common"
  exit 1
fi
if ! grep -q 'source \"${ROOT_DIR}/tools/perf/lib/bench_compare_common.sh\"' "$MICRO_STAT"; then
  test_fail "$SMOKE_NAME: micro_stat does not source bench_compare_common"
  exit 1
fi
if ! grep -q 'source \"${ROOT_DIR}/tools/perf/lib/aot_helpers.sh\"' "$MICRO_STAT"; then
  test_fail "$SMOKE_NAME: micro_stat does not source aot_helpers"
  exit 1
fi
if ! grep -q 'perf_ny_${KEY}.${BASHPID}.exe' "$BENCH_COMPARE"; then
  test_fail "$SMOKE_NAME: bench_compare does not use pid-suffixed AOT exe path"
  exit 1
fi

if ! grep -q 'NYASH_LLVM_FAST=1' "$AOT_HELPERS"; then
  test_fail "$SMOKE_NAME: aot_helpers does not pin NYASH_LLVM_FAST=1"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_FAST_INT="${NYASH_LLVM_FAST_INT:-1}"' "$AOT_HELPERS"; then
  test_fail "$SMOKE_NAME: aot_helpers does not pin FAST_INT default"
  exit 1
fi
if ! grep -q 'NYASH_GC_MODE="${NYASH_GC_MODE:-off}"' "$AOT_HELPERS"; then
  test_fail "$SMOKE_NAME: aot_helpers does not pin AOT GC mode default"
  exit 1
fi
if ! grep -q 'NYASH_SCHED_POLL_IN_SAFEPOINT="${NYASH_SCHED_POLL_IN_SAFEPOINT:-0}"' "$AOT_HELPERS"; then
  test_fail "$SMOKE_NAME: aot_helpers does not pin AOT safepoint poll default"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_WHOLE_ARCHIVE="${NYASH_LLVM_LINK_WHOLE_ARCHIVE:-0}"' "$MICRO_STAT"; then
  test_fail "$SMOKE_NAME: micro_stat does not pin NYASH_LLVM_LINK_WHOLE_ARCHIVE"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_GC_SECTIONS="${NYASH_LLVM_LINK_GC_SECTIONS:-1}"' "$MICRO_STAT"; then
  test_fail "$SMOKE_NAME: micro_stat does not pin NYASH_LLVM_LINK_GC_SECTIONS"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_WHOLE_ARCHIVE="${NYASH_LLVM_LINK_WHOLE_ARCHIVE:-0}"' "$MICRO_ASM"; then
  test_fail "$SMOKE_NAME: micro_asm does not pin NYASH_LLVM_LINK_WHOLE_ARCHIVE"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_GC_SECTIONS="${NYASH_LLVM_LINK_GC_SECTIONS:-1}"' "$MICRO_ASM"; then
  test_fail "$SMOKE_NAME: micro_asm does not pin NYASH_LLVM_LINK_GC_SECTIONS"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_WHOLE_ARCHIVE="${NYASH_LLVM_LINK_WHOLE_ARCHIVE:-0}"' "$MICRO_LADDER"; then
  test_fail "$SMOKE_NAME: micro_ladder does not pin NYASH_LLVM_LINK_WHOLE_ARCHIVE"
  exit 1
fi
if ! grep -q 'NYASH_LLVM_LINK_GC_SECTIONS="${NYASH_LLVM_LINK_GC_SECTIONS:-1}"' "$MICRO_LADDER"; then
  test_fail "$SMOKE_NAME: micro_ladder does not pin NYASH_LLVM_LINK_GC_SECTIONS"
  exit 1
fi
if ! grep -q 'NYASH_SCHED_POLL_IN_SAFEPOINT=\${NYASH_SCHED_POLL_IN_SAFEPOINT:-0}' "$BENCH_ENV"; then
  test_fail "$SMOKE_NAME: bench_env does not pin safepoint poll policy default"
  exit 1
fi

test_pass "$SMOKE_NAME"
