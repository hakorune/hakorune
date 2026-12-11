#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
FIXTURE="$ROOT_DIR/apps/tests/ring1_console_provider/console_warn_error_min.hako"
CORPUS="$ROOT_DIR/apps/tests/corpus/manifest.json"
RING1_MOD="$ROOT_DIR/crates/hakorune_runtime/src/providers/ring1/mod.rs"
PROVIDER_LOCK="$ROOT_DIR/crates/hakorune_runtime/src/runtime/provider_lock/mod.rs"
PLUGIN_HOST="$ROOT_DIR/crates/hakorune_runtime/src/runtime/plugin_host.rs"
CONSOLE_PROVIDER="$ROOT_DIR/crates/hakorune_runtime/src/providers/ring1/console/mod.rs"
source "$(dirname "$0")/lib/guard_common.sh"

TAG="ring1-console-provider-guard"

cd "$ROOT_DIR"
echo "[$TAG] checking ring1 console provider wiring"

guard_require_command "$TAG" rg
guard_require_command "$TAG" jq
guard_require_files "$TAG" \
  "$FIXTURE" \
  "$CORPUS" \
  "$RING1_MOD" \
  "$PROVIDER_LOCK" \
  "$PLUGIN_HOST" \
  "$CONSOLE_PROVIDER"

guard_expect_in_file "$TAG" '^pub mod console;' "$RING1_MOD" "ring1 mod must export console"
guard_expect_in_file "$TAG" 'set_consolebox_provider' "$PROVIDER_LOCK" "provider_lock must expose set_consolebox_provider"
guard_expect_in_file "$TAG" 'new_consolebox_provider_instance' "$PROVIDER_LOCK" "provider_lock must expose new_consolebox_provider_instance"
guard_expect_in_file "$TAG" 'Ring1ConsoleService' "$PLUGIN_HOST" "plugin_host must wire ring1 console provider"
guard_expect_in_file "$TAG" 'Ring1ConsoleService' "$CONSOLE_PROVIDER" "console provider implementation must define Ring1ConsoleService"


if ! jq -e --arg path "${FIXTURE#"$ROOT_DIR/"}" --arg output '[Console WARN] ring1-console-warn
[Console ERROR] ring1-console-error
CONSOLE_PROVIDER_OK warn=1 error=1' \
  '.rows[] | select(.path == $path and .expected.exit == 0 and .expected.program_stdout == $output)' \
  "$CORPUS" >/dev/null; then
  echo "[$TAG] corpus must preserve the provider runtime expectation" >&2
  exit 1
fi

echo "[$TAG] ok"
