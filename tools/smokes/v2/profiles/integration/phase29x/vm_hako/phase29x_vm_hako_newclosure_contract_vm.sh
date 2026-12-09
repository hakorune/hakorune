#!/usr/bin/env bash
# Preserve the compiler-side NewClosure schema acceptance check.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../../../../../../.." && pwd)"
cd "$ROOT_DIR"
output="$(cargo test --lib mir_json_allowlist_accepts_new_closure -- --nocapture 2>&1)" || {
  printf '%s\n' "$output" >&2
  exit 1
}
if ! printf '%s\n' "$output" | grep -q '^test result: ok\. 1 passed;'; then
  printf '%s\n' "$output" >&2
  exit 1
fi
