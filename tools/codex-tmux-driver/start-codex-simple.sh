#!/bin/bash
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
# 最もシンプルな起動方法

# 環境変数設定
export CODEX_REAL_BIN="${CODEX_REAL_BIN:-codex}"
export CODEX_HOOK_SERVER=ws://localhost:8770
export CODEX_HOOK_BANNER=false

# ラッパー起動（2>/dev/nullを削除）
exec node "$SCRIPT_DIR/codex-hook-wrapper.js" "$@"
