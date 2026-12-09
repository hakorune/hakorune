#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="k2-wide-stageb-numeric-literal-suffix-alignment"
cd "$ROOT_DIR"
rg -F -q 'is_alnum_or_underscore' lang/src/compiler/parser/scan/parser_common_utils_box.hako
rg -F -q 'declared_type' lang/src/compiler/parser/scan/parser_number_scan_box.hako
rg -F -q 'declared_type' lang/src/compiler/stage1/json_program_box.hako

echo "[$TAG] ok"
