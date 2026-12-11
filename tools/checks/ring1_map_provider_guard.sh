#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
FIXTURE="$ROOT_DIR/apps/tests/ring1_map_provider/map_get_set_min.hako"
CORPUS="$ROOT_DIR/apps/tests/corpus/manifest.json"
RING1_MOD="$ROOT_DIR/crates/hakorune_runtime/src/providers/ring1/mod.rs"
PROVIDER_LOCK="$ROOT_DIR/crates/hakorune_runtime/src/runtime/provider_lock/mod.rs"
PLUGIN_HOST="$ROOT_DIR/crates/hakorune_runtime/src/runtime/plugin_host.rs"
source "$(dirname "$0")/lib/guard_common.sh"

TAG="ring1-map-provider-guard"

cd "$ROOT_DIR"
echo "[$TAG] checking ring1 map provider wiring"

guard_require_command "$TAG" rg
guard_require_files "$TAG" "$FIXTURE" "$RING1_MOD" "$PROVIDER_LOCK" "$PLUGIN_HOST" "$CORPUS"

guard_expect_in_file "$TAG" '^pub mod map;' "$RING1_MOD" "ring1 mod must export map"
guard_expect_in_file "$TAG" 'set_mapbox_provider' "$PROVIDER_LOCK" "provider_lock must expose set_mapbox_provider"
guard_expect_in_file "$TAG" 'new_mapbox_provider_instance' "$PROVIDER_LOCK" "provider_lock must expose new_mapbox_provider_instance"
guard_expect_in_file "$TAG" 'Ring1MapService' "$PLUGIN_HOST" "plugin_host must wire ring1 map provider"

guard_require_command "$TAG" jq
jq -e --arg path "${FIXTURE#"$ROOT_DIR/"}" --arg out 'MAP_PROVIDER_OK size=2 get_a=11 has_b=1' \
  'any(.rows[]; .path == $path and .expected.exit == 0 and .expected.program_stdout == $out)' \
  "$CORPUS" >/dev/null || guard_fail "$TAG" "missing corpus contract for $FIXTURE"

echo "[$TAG] ok"
