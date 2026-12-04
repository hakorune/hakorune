#!/bin/bash
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
# クリーンな表示のためのCodex起動スクリプト

# 環境変数設定
export CODEX_REAL_BIN="${CODEX_REAL_BIN:-codex}"
export CODEX_HOOK_SERVER=ws://localhost:8770
export CODEX_HOOK_BANNER=false

# エコー機能を有効化（入力を画面に表示）
export CODEX_HOOK_ECHO_INJECT=true

# デバッグログをファイルにリダイレクト
exec node "$SCRIPT_DIR/codex-hook-wrapper.js" "$@" 2>/tmp/codex-debug.log
