#!/usr/bin/env bash
# Check that public MIR JSON emits a StringBox.length Method call.

set -euo pipefail

source "$(dirname "$0")/../../../../lib/test_runner.sh"
require_env || exit 2

input="$NYASH_ROOT/apps/tests/corpus/string-length/probes/literal-if.hako"
output="$(mktemp --suffix .json)"
trap 'rm -f "$output"' EXIT

if ! NYASH_DISABLE_PLUGINS=1 HAKO_ALLOW_NYASH=1 \
    "$NYASH_BIN" --no-optimize --emit-mir-json "$output" --backend mir "$input"; then
    test_fail "StringBox.length: public MIR JSON emission failed"
    exit 1
fi

if ! jq -e 'any(.functions[] | select(.name == "main") | .blocks[].instructions[];
    .op == "mir_call" and .mir_call.callee.type == "Method" and
    .mir_call.callee.box_name == "StringBox" and .mir_call.callee.name == "length")' \
    "$output" >/dev/null; then
    test_fail "StringBox.length: missing Method in public MIR JSON"
    exit 1
fi

test_pass "StringBox.length Method in public MIR JSON"
