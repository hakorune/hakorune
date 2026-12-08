#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

usage() {
  cat <<USAGE
Usage:
  $0 perf-surface [--target file.hako] [--methods a,b] [--contract-version v1]
  $0 perf-surface-contract [--out report.txt]
  $0 replacement-front-report --report target/.../report.out [options]
  $0 llvm-pipeline-inventory [--repo-root repo] [--format kv|summary]
  $0 fastmem-capability-inventory (--report target/.../report.out | --ast-json ast.json | --program-json program.json | --mir-json mir.json) [options]
  $0 fastmem-mir-to-llvm-producer-report --mir-json mir.json [--out report.kv]
  $0 fastmem-check (--report target/.../report.out | --inventory report.kv | --ast-json ast.json | --program-json program.json | --mir-json mir.json) [options]
  $0 fastmem-producer-parity --baseline bridge.kv --candidate llvm.kv
  $0 fastpath-explain (--app app.hako | --mir-json app.mir.json) [options]
  $0 fastpath-check (--app app.hako | --mir-json app.mir.json) [options]
  $0 state-explain (--app app.hako | --mir-json app.mir.json) [options]
  $0 inspect scope|route|mark|diff|shape|origin-footprint-c-reference [options]
  $0 boxcall-contract [--out report.kv] [--include-plugin-catalog-sample]
  $0 collection-visible-contract [--out report.kv]
  $0 optimizer-schedule [--format kv|summary] [--out report.kv]
  $0 semantic-refresh-inventory [--out report.kv]

Tool surfaces:
  perf-surface        source-level allocator hot-path risk inventory
  perf-surface-contract
                      report vocabulary for perf-surface
  replacement-front-report
                      read-only replacement-front benchmark report explanation
  llvm-pipeline-inventory
                      read-only LLVM runner pipeline debt inventory
  fastmem-capability-inventory
                      read-only fastmem / memory fast-path capability inventory
  fastmem-mir-to-llvm-producer-report
                      read-only MIR-to-LLVM FastMemory producer evidence report
  fastmem-check       CI-style verifier over fastmem inventory fields
  fastmem-producer-parity
                      compare replacement-front reports through the producer-neutral
                      FastMemory parity contract
  fastpath-explain    read-only FastPath / RouteDecision metadata explanation
                      with optional --profile / --group report scoping
  fastpath-check      CI-style RouteDecision profile check for current
                      direct-exact / replacement-front optimization work
  state-explain       read-only state bucket / direct-state metadata explanation
  inspect             read-only scope/route/mark/diff/shape artifact query surface
  boxcall-contract    read-only BoxCallable / TypeAbiCatalog boundary contract
  collection-visible-contract
                      read-only collection visible semantics boundary contract
  optimizer-schedule  read-only MIR optimizer visible schedule explanation
  semantic-refresh-inventory
                      read-only semantic refresh duplicate entry inventory

Boundary:
  mir_tools does not rewrite source, choose keepers, run benchmarks, or own MIR
  lowering policy.
USAGE
}

case "${1:-}" in
  help|--help|-h)
    usage
    exit 0
    ;;
esac

if [ "${1:-}" = "fastpath-explain" ]; then
  shift
  exec bash "$ROOT/tools/mir_tools/fastpath_explain.sh" "$@"
fi

if [ "${1:-}" = "fastpath-check" ]; then
  shift
  exec bash "$ROOT/tools/mir_tools/fastpath_check.sh" "$@"
fi

if [ "${1:-}" = "state-explain" ]; then
  shift
  exec bash "$ROOT/tools/mir_tools/state_explain.sh" "$@"
fi

if [ "${1:-}" = "inspect" ] && [ "${2:-}" = "origin-footprint-c-reference" ]; then
  shift 2
  exec python3 "$ROOT/tools/mir_tools/inspect_origin_footprint_c_reference.py" "$@"
fi

if [ "${1:-}" = "inspect" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/inspect_scope_dump.py" "$@"
fi

if [ "${1:-}" = "boxcall-contract" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/boxcall_contract.py" "$@"
fi

if [ "${1:-}" = "collection-visible-contract" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/collection_visible_contract.py" "$@"
fi

if [ "${1:-}" = "optimizer-schedule" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/optimizer_schedule.py" "$@"
fi

if [ "${1:-}" = "semantic-refresh-inventory" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/semantic_refresh_inventory.py" "$@"
fi

if [ "${1:-}" = "perf-surface" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/perf_surface_inventory.py" "$@"
fi

if [ "${1:-}" = "perf-surface-contract" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/perf_surface_contract.py" "$@"
fi

if [ "${1:-}" = "replacement-front-report" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/replacement_front_report.py" "$@"
fi

if [ "${1:-}" = "llvm-pipeline-inventory" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/llvm_pipeline_inventory.py" "$@"
fi

if [ "${1:-}" = "fastmem-capability-inventory" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/fastmem_capability_inventory.py" "$@"
fi

if [ "${1:-}" = "fastmem-mir-to-llvm-producer-report" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/fastmem_mir_to_llvm_producer_report.py" "$@"
fi

if [ "${1:-}" = "fastmem-check" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/fastmem_check.py" "$@"
fi

if [ "${1:-}" = "fastmem-producer-parity" ]; then
  shift
  exec python3 "$ROOT/tools/mir_tools/fastmem_producer_parity.py" "$@"
fi

usage >&2
exit 2
