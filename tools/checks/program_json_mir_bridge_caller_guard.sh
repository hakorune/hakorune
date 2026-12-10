#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

# Archived engineering evidence can still refer to the removed Rust bridge.
if rg -n 'program_json_mir_bridge\.sh|program_json_mir_bridge_emit' tools \
  -g '*.sh' \
  -g '!tools/checks/program_json_mir_bridge_caller_guard.sh' \
  -g '!tools/archive/**' \
  -g '!tools/smokes/v2/profiles/archive/**'; then
  echo "[program-json-mir-bridge-caller-guard] retired Rust bridge caller remains" >&2
  exit 1
fi

echo "[program-json-mir-bridge-caller-guard] ok"
