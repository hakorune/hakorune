#!/usr/bin/env bash
# Keep the source compiler rejection for early exit from a co scope.
set -euo pipefail
source "$(dirname "$0")/../../../lib/test_runner.sh"
require_env || exit 2

FIXTURE="$NYASH_ROOT/apps/tests/async-co-task-scope-early-return-fail/main.hako"
if output=$("$NYASH_BIN" --backend mir --verify --dump-mir "$FIXTURE" 2>&1); then
  test_fail "co task scope: compiler accepted the early exit"
  exit 1
fi
if ! grep -Fq '[freeze:contract][co/early-exit-unsupported]' <<<"$output"; then
  printf '%s\n' "$output" >&2
  test_fail "co task scope: expected the early-exit rejection"
  exit 1
fi

test_pass "co task scope: named early-exit rejection"
