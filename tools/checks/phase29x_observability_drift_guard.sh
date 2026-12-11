#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
CATEGORIES="$ROOT_DIR/tools/checks/phase29x_observability_categories.txt"
TRACKER="$ROOT_DIR/crates/hakorune_runtime/src/runtime/leak_tracker.rs"
DOC="$ROOT_DIR/docs/development/current/main/phases/phase-29x/29x-88-observability-drift-guard-ssot.md"
GATE="$ROOT_DIR/tools/smokes/v2/profiles/integration/apps/phase29x_observability_drift_guard_vm.sh"

cd "$ROOT_DIR"

echo "[observability-drift-guard] checking X61 observability drift wiring"

if ! command -v rg >/dev/null 2>&1; then
  echo "[observability-drift-guard] ERROR: rg is required" >&2
  exit 2
fi

for required in "$CATEGORIES" "$TRACKER" "$DOC"; do
  if [[ ! -f "$required" ]]; then
    echo "[observability-drift-guard] ERROR: required file missing: $required"
    exit 1
  fi
done

if [[ ! -f "$GATE" ]]; then
  echo "[observability-drift-guard] ERROR: gate missing: $GATE"
  exit 1
fi

if ! rg -q '^Decision: accepted$' "$DOC"; then
  echo "[observability-drift-guard] ERROR: X61 SSOT decision drift (expected Decision: accepted)"
  exit 1
fi

EXPECTED=(handles locals temps heap_fields singletons)
mapfile -t ACTUAL < <(grep -v '^[[:space:]]*#' "$CATEGORIES" | sed '/^[[:space:]]*$/d')

if [[ "${#ACTUAL[@]}" -ne 5 ]]; then
  echo "[observability-drift-guard] ERROR: category inventory count drift (expected=5 got=${#ACTUAL[@]})"
  exit 1
fi

UNIQUE_COUNT="$(printf '%s\n' "${ACTUAL[@]}" | sort -u | wc -l | tr -d ' ')"
if [[ "$UNIQUE_COUNT" -ne 5 ]]; then
  echo "[observability-drift-guard] ERROR: category inventory contains duplicate entries"
  exit 1
fi

for i in "${!EXPECTED[@]}"; do
  if [[ "${ACTUAL[$i]}" != "${EXPECTED[$i]}" ]]; then
    echo "[observability-drift-guard] ERROR: category order drift at index $i (expected='${EXPECTED[$i]}' got='${ACTUAL[$i]}')"
    exit 1
  fi
done

previous_line=0
for cat in "${EXPECTED[@]}"; do
  line="$(rg -nF "[lifecycle/leak]   ${cat}: {" "$TRACKER" | cut -d: -f1)"
  if [[ ! "$line" =~ ^[0-9]+$ ]] || (( line <= previous_line )); then
    echo "[observability-drift-guard] ERROR: expected one ordered leak category emitter: $cat" >&2
    exit 1
  fi
  previous_line="$line"
  if ! rg -Fq "$cat" "$DOC"; then
    echo "[observability-drift-guard] ERROR: SSOT missing category: $cat" >&2
    exit 1
  fi
done

echo "[observability-drift-guard] ok"
