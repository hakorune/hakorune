#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="k2-wide-inline-plan-soft-leaf"
cd "$ROOT_DIR"
source tools/checks/lib/cargo_test_filter_group.sh

echo "[$TAG] running M11c-soft-leaf guard"

run_cargo_test_filter_group "$TAG" "inline plan preservation" \
  inline_runes_keep_request_and_fallback

rg -F -q 'refresh_module_rune_plans(module)' src/mir/optimizer/core.rs
rg -F -q 'DEFAULT_LEAF_INLINE_MAX_INSTRUCTIONS' src/mir/inline_leaf.rs
rg -F -q 'is_supported_leaf_instruction' src/mir/inline_leaf.rs
rg -F -q 'M11c-soft-leaf' docs/development/current/main/design/inline-plan-ssot.md
rg -F -q '`M11c-soft-leaf` is retired.' docs/development/current/main/phases/phase-293x/293x-048-M11C-SOFT-LEAF-INLINE.md

if rg -F -q 'inline_soft_leaf' lang/c-abi/shims -g '*.inc'; then
  echo "[$TAG] ERROR: .inc must not own M11c-soft-leaf inline decisions" >&2
  exit 1
fi

echo "[$TAG] ok"
