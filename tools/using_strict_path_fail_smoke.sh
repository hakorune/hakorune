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
using "./definitely_missing_12345.hako" as Miss
static box Main { main(args) { return 0 } }
HAKO

if (cd "$ROOT_DIR" && NYASH_ENABLE_USING=1 NYASH_USING_STRICT=1 \
  "$BIN" --backend mir --verify --dump-mir "$work_dir/main.hako") >"$work_dir/dump.log" 2>&1; then
  echo "FAIL: strict using unexpectedly accepted a missing file path" >&2
  exit 1
fi
if ! rg -q 'using: file paths are disallowed.*definitely_missing_12345' "$work_dir/dump.log"; then
  cat "$work_dir/dump.log" >&2
  exit 1
fi

echo "PASS: strict using rejected the missing file path" >&2
