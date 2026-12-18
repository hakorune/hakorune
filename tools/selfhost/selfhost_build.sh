#!/usr/bin/env bash
# selfhost_build.sh — Direct/core-first selfhost facade
#
# Goals:
# - Take a Hako source (.hako), compile MIR/EXE requests through direct MIR.
# - Keep direct MIR, EXE artifact, run, and route-main logic in helper files.
# - Optionally build and run a closed EXE to verify the exit code.
# - Optionally build an executable via ny-llvmc.
#
# Usage:
#   tools/selfhost/selfhost_build.sh --in source.hako (--mir-out out.json | --exe out | --run)
#   tools/selfhost/selfhost_build.sh --mir-in input.mir.json --exe out
#   Options:
#     --in FILE     Input .hako source file (required unless --mir-in is used)
#     --json FILE   Retired wrapper surface (compat-only; rejected with redirect)
#     --run         Build and run a closed EXE
#     --mir FILE    Compat alias for --mir-out
#     --mir-out FILE Emit MIR(JSON) to FILE; MIR-only requests use the direct route
#     --mir-in FILE Existing MIR(JSON) input for EXE/run routes; never re-emits source
#     --exe FILE    Build native EXE via ny-llvmc
#     --nyrt DIR    Runtime directory for --exe/--run (passed as ny-llvmc --nyrt
#                   and hakorune --emit-exe-nyrt)
#     --keep-tmp    Retired; archived Program(JSON v0) probe lives under tools/archive/legacy-selfhost/engineering/
#     --core        Deprecated (JoinIR Core は常時 ON のため無視・警告のみ)
#     --strict      Phase 81: Enable Strict mode (fail-fast, no fallback)
#   Env:
#     NYASH_BIN: path to hakorune/nyash binary (auto-detected if omitted)
#     NYASH_ROOT: repo root (auto-detected)
#     NYASH_JOINIR_STRICT: Set to 1 for Strict mode
#
set -euo pipefail

ROOT="${NYASH_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}"
BIN="${NYASH_BIN:-}"
HAKORUNE_BIN_PATH="$ROOT/target/release/hakorune"
LEGACY_NYASH_BIN_PATH="$ROOT/target/release/nyash"
if [ -z "${BIN}" ]; then
  if [ -x "$HAKORUNE_BIN_PATH" ]; then BIN="$HAKORUNE_BIN_PATH";
  elif [ -x "$LEGACY_NYASH_BIN_PATH" ]; then BIN="$LEGACY_NYASH_BIN_PATH";
  else echo "[selfhost] error: NYASH_BIN not set and no Hakorune binary found under target/release" >&2; exit 2; fi
fi
SMOKE_ENV_SKIP_EXPORTS=1
if [ -f "$ROOT/tools/smokes/v2/lib/env.sh" ]; then
  source "$ROOT/tools/smokes/v2/lib/env.sh"
fi
if [ -f "$ROOT/tools/selfhost/lib/selfhost_progress.sh" ]; then
  # Stable phase progress helpers are shared by direct / run / EXE routes.
  source "$ROOT/tools/selfhost/lib/selfhost_progress.sh"
fi
if [ -f "$ROOT/tools/selfhost/lib/selfhost_build_direct.sh" ]; then
  # Direct MIR owner lives in its own helper file.
  # Keep this script focused on run / exe-artifact / dispatcher routing.
  source "$ROOT/tools/selfhost/lib/selfhost_build_direct.sh"
fi
if [ -f "$ROOT/tools/selfhost/lib/selfhost_build_run.sh" ]; then
  # Run route helpers live in their own helper file.
  # Keep this script focused on exe-artifact / dispatcher routing.
  source "$ROOT/tools/selfhost/lib/selfhost_build_run.sh"
fi
if [ -f "$ROOT/tools/selfhost/lib/selfhost_build_exe.sh" ]; then
  # EXE artifact owner lives in its own helper file.
  # Keep this script focused on dispatcher routing.
  source "$ROOT/tools/selfhost/lib/selfhost_build_exe.sh"
fi
if [ -f "$ROOT/tools/selfhost/lib/selfhost_build_route.sh" ]; then
  # Route-main orchestration lives in its own helper file.
  # Keep this script as a thin facade over the route main.
  source "$ROOT/tools/selfhost/lib/selfhost_build_route.sh"
fi

selfhost_build_main "$@"
