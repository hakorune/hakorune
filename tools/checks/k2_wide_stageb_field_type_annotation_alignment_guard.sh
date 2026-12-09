#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="k2-wide-stageb-field-type-annotation-alignment"
cd "$ROOT_DIR"

rg -F -q 'StageBUserBoxDeclScannerBox' lang/src/compiler/build/build_program_fragment_box.hako
rg -F -q 'user_box_decls' lang/src/compiler/entry/stageb/stageb_user_box_decl_scanner_box.hako
rg -F -q 'field_decls' lang/src/compiler/entry/stageb/stageb_user_box_decl_scanner_box.hako

echo "[$TAG] ok"
