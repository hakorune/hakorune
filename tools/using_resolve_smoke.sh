#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
HAKORUNE_BIN="$ROOT_DIR/target/release/hakorune"
LEGACY_NYASH_BIN="$ROOT_DIR/target/release/nyash"
if [ -n "${NYASH_BIN:-}" ]; then
  BIN="$NYASH_BIN"
elif [ -x "$HAKORUNE_BIN" ]; then
  BIN="$HAKORUNE_BIN"
else
  BIN="$LEGACY_NYASH_BIN"
fi

if [ ! -x "$BIN" ]; then
  cargo build --release --features llvm >/dev/null
  BIN="$HAKORUNE_BIN"
fi

work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
cat >"$work_dir/main.hako" <<'HAKO'
static box Main { main(args) { return 0 } }
HAKO

cd "$ROOT_DIR"
if ! NYASH_DISABLE_PLUGINS=1 "$BIN" --backend mir --verify \
  --emit-exe "$work_dir/main" --emit-exe-nyrt "${NYASH_EMIT_EXE_NYRT:-$ROOT_DIR/target/release}" \
  "$work_dir/main.hako" --using 'sh_core as Util' >"$work_dir/emit.log" 2>&1; then
  cat "$work_dir/emit.log" >&2
  exit 1
fi
if ! "$work_dir/main"; then
  echo "FAIL: using resolve (CLI module alias)" >&2
  exit 1
fi

echo "PASS: using resolve (CLI module alias)" >&2
