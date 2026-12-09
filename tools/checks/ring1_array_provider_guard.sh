#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
FIXTURE="$ROOT_DIR/apps/tests/ring1_array_provider/array_size_push_min.hako"
STRING_FIXTURE="$ROOT_DIR/apps/tests/ring1_array_provider/array_string_set_min.hako"
SHADOW_FIXTURE="$ROOT_DIR/apps/tests/ring1_array_provider/array_string_shadow_guard_min.hako"
CORPUS="$ROOT_DIR/apps/tests/corpus/manifest.json"
RING1_MOD="$ROOT_DIR/src/providers/ring1/mod.rs"
PROVIDER_LOCK="$ROOT_DIR/src/runtime/provider_lock/mod.rs"
PLUGIN_HOST="$ROOT_DIR/src/runtime/plugin_host.rs"
source "$(dirname "$0")/lib/guard_common.sh"

TAG="ring1-array-provider-guard"

cd "$ROOT_DIR"
echo "[$TAG] checking ring1 array provider wiring"

guard_require_command "$TAG" rg
guard_require_files "$TAG" "$FIXTURE" "$STRING_FIXTURE" "$SHADOW_FIXTURE" "$RING1_MOD" "$PROVIDER_LOCK" "$PLUGIN_HOST" "$CORPUS"

guard_expect_in_file "$TAG" '^pub mod array;' "$RING1_MOD" "ring1 mod must export array"
guard_expect_in_file "$TAG" 'set_arraybox_provider' "$PROVIDER_LOCK" "provider_lock must expose set_arraybox_provider"
guard_expect_in_file "$TAG" 'new_arraybox_provider_instance' "$PROVIDER_LOCK" "provider_lock must expose new_arraybox_provider_instance"
guard_expect_in_file "$TAG" 'Ring1ArrayService' "$PLUGIN_HOST" "plugin_host must wire ring1 array provider"

guard_require_command "$TAG" jq
jq -e --arg path "${FIXTURE#"$ROOT_DIR/"}" --arg out 'ARRAY_PROVIDER_OK size=2 get0=11'   'any(.rows[]; .path == $path and .expected.exit == 0 and .expected.program_stdout == $out)'   "$CORPUS" >/dev/null || guard_fail "$TAG" "missing corpus contract for $FIXTURE"
jq -e --arg path "${STRING_FIXTURE#"$ROOT_DIR/"}" --arg out 'ARRAY_STRING_SET_OK size=1'   'any(.rows[]; .path == $path and .expected.exit == 0 and .expected.program_stdout == $out)'   "$CORPUS" >/dev/null || guard_fail "$TAG" "missing corpus contract for $STRING_FIXTURE"
jq -e --arg path "${SHADOW_FIXTURE#"$ROOT_DIR/"}" --arg out 'ARRAY_STRING_SHADOW_GUARD_OK handled=1 got=1'   'any(.rows[]; .path == $path and .expected.exit == 0 and .expected.program_stdout == $out)'   "$CORPUS" >/dev/null || guard_fail "$TAG" "missing corpus contract for $SHADOW_FIXTURE"

echo "[$TAG] ok"
