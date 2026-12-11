#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
FIXTURE="$ROOT_DIR/apps/tests/ring1_path_provider/path_join_exists_min.hako"
CORPUS="$ROOT_DIR/apps/tests/corpus/manifest.json"
RING1_MOD="$ROOT_DIR/crates/hakorune_runtime/src/providers/ring1/mod.rs"
PROVIDER_LOCK="$ROOT_DIR/crates/hakorune_runtime/src/runtime/provider_lock/mod.rs"
PROVIDER_LOCK_PATH="$ROOT_DIR/crates/hakorune_runtime/src/runtime/provider_lock/path.rs"
PLUGIN_HOST="$ROOT_DIR/crates/hakorune_runtime/src/runtime/plugin_host.rs"
PATH_PROVIDER="$ROOT_DIR/crates/hakorune_runtime/src/providers/ring1/path/mod.rs"
PATH_BOX="$ROOT_DIR/crates/hakorune_runtime/src/boxes/path_box.rs"
BUILTIN_FACTORY="$ROOT_DIR/crates/hakorune_runtime/src/box_factory/builtin.rs"
source "$(dirname "$0")/lib/guard_common.sh"

TAG="ring1-path-provider-guard"

cd "$ROOT_DIR"
echo "[$TAG] checking ring1 path provider wiring"

guard_require_command "$TAG" rg
guard_require_command "$TAG" jq
guard_require_files "$TAG" \
  "$FIXTURE" \
  "$CORPUS" \
  "$RING1_MOD" \
  "$PROVIDER_LOCK" \
  "$PROVIDER_LOCK_PATH" \
  "$PLUGIN_HOST" \
  "$PATH_PROVIDER" \
  "$PATH_BOX" \
  "$BUILTIN_FACTORY"

guard_expect_in_file "$TAG" '^pub mod path;' "$RING1_MOD" "ring1 mod must export path"
guard_expect_in_file "$TAG" 'PathService' "$PROVIDER_LOCK" "provider_lock must expose PathService"
guard_expect_in_file "$TAG" 'set_pathbox_provider' "$PROVIDER_LOCK" "provider_lock must expose set_pathbox_provider"
guard_expect_in_file "$TAG" 'get_pathbox_provider_instance' "$PROVIDER_LOCK" "provider_lock must expose get_pathbox_provider_instance"
guard_expect_in_file "$TAG" 'get_pathbox_provider_instance' "$PROVIDER_LOCK_PATH" "provider_lock/path must define get_pathbox_provider_instance"
guard_expect_in_file "$TAG" 'Ring1PathService' "$PLUGIN_HOST" "plugin_host must wire ring1 path provider"
guard_expect_in_file "$TAG" 'Ring1PathService' "$PATH_PROVIDER" "path provider implementation must define Ring1PathService"
guard_expect_in_file "$TAG" 'PathBox' "$BUILTIN_FACTORY" "builtin factory must advertise PathBox creation route"
guard_expect_in_file "$TAG" 'PathBox::try_new' "$PATH_PROVIDER" "Ring1 constructor must use provider-backed PathBox creation"

guard_expect_in_file "$TAG" 'new PathBox' "$FIXTURE" "fixture must instantiate PathBox directly"
guard_expect_in_file "$TAG" 'join\("apps", "tests"\)' "$FIXTURE" "fixture must verify provider-backed join behavior"

if ! jq -e --arg path "${FIXTURE#"$ROOT_DIR/"}" --arg output 'PATH_PROVIDER_OK join=apps/tests norm=apps/tests' \
  '.rows[] | select(.path == $path and .expected.exit == 0 and .expected.program_stdout == $output)' \
  "$CORPUS" >/dev/null; then
  echo "[$TAG] corpus must preserve the provider runtime expectation" >&2
  exit 1
fi

echo "[$TAG] ok"
