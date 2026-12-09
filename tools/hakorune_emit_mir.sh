#!/usr/bin/env bash
# hakorune_emit_mir.sh — explicit compatibility emit diagnostics
#
# Usage: tools/hakorune_emit_mir.sh <input.hako> <out.json>
# Notes:
#  - Captures mode-B compatibility Program(JSON v0) and supports explicit direct MIR emit.
#  - Selfhost safety defaults: strict+planner_required ON for this helper unless caller overrides
#    `HAKO_JOINIR_STRICT` / `HAKO_JOINIR_PLANNER_REQUIRED`.
#  - Keeps defaults conservative: no global flips; this is a helper for dev/CI scripts.

set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 <input.hako> <out.json>" >&2
  exit 2
fi

IN="$1"
OUT="$2"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
if ROOT_GIT=$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel 2>/dev/null); then
  ROOT="$ROOT_GIT"
else
  ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
fi

# shellcheck source=/dev/null
source "$ROOT/tools/selfhost/lib/stageb_program_json_capture.sh"
# shellcheck source=/dev/null
source "$ROOT/tools/lib/program_json_v0_compat.sh"

if [ ! -f "$IN" ]; then
  echo "[FAIL] input not found: $IN" >&2
  exit 1
fi

# Resolve Hakorune binary (simple detection; test_runner may override later if sourced)
HAKORUNE_BIN_PATH="$ROOT/target/release/hakorune"
LEGACY_NYASH_BIN_PATH="$ROOT/target/release/nyash"
if [ -z "${NYASH_BIN:-}" ]; then
  if [ -x "$HAKORUNE_BIN_PATH" ]; then
    export NYASH_BIN="$HAKORUNE_BIN_PATH"
  else
    export NYASH_BIN="$LEGACY_NYASH_BIN_PATH"
  fi
fi

CODE="$(cat "$IN")"
STAGEB_JOINIR_STRICT="${HAKO_JOINIR_STRICT:-1}"
STAGEB_JOINIR_PLANNER_REQUIRED="${HAKO_JOINIR_PLANNER_REQUIRED:-1}"

extract_using_imports_json_from_source() {
  local src_file="$1"
  python3 - "$src_file" <<'PY'
import json
import pathlib
import re
import sys

path = pathlib.Path(sys.argv[1])
try:
    text = path.read_text(encoding="utf-8")
except Exception:
    print("{}")
    raise SystemExit(0)

imports = {}
for raw in text.splitlines():
    line = raw.split("//", 1)[0].strip()
    if not line.startswith("using "):
        continue
    if line.endswith(";"):
        line = line[:-1].strip()
    body = line[len("using "):].strip()
    if not body:
        continue

    alias = None
    target = body
    if " as " in body:
        target, alias = body.rsplit(" as ", 1)
        target = target.strip()
        alias = alias.strip()

    if not target:
        continue

    if len(target) >= 2 and target[0] == target[-1] and target[0] in ("'", '"'):
        target = target[1:-1]
    if not target:
        continue

    if not alias:
        parts = [p for p in re.split(r"[./]", target) if p]
        if not parts:
            continue
        alias = parts[-1]

    if not alias:
        continue

    imports[alias] = target

print(json.dumps(imports, separators=(",", ":")))
PY
}

merge_import_maps_json() {
  local left_json="${1-}"
  local right_json="${2-}"
  if [ -z "$left_json" ]; then
    left_json='{}'
  fi
  if [ -z "$right_json" ]; then
    right_json='{}'
  fi
  python3 - "$left_json" "$right_json" <<'PY'
import json
import sys

def parse_obj(raw):
    if raw is None or str(raw).strip() == "":
        return {}
    try:
        v = json.loads(raw)
    except Exception:
        return {}
    return v if isinstance(v, dict) else {}

left = parse_obj(sys.argv[1] if len(sys.argv) > 1 else "{}")
right = parse_obj(sys.argv[2] if len(sys.argv) > 2 else "{}")
out = dict(left)
out.update(right)
print(json.dumps(out, separators=(",", ":")))
PY
}

merge_program_json_imports() {
  local prog_json="$1"
  local imports_json="${2-}"
  if [ -z "$imports_json" ]; then
    imports_json='{}'
  fi
  python3 - "$prog_json" "$imports_json" <<'PY'
import json
import sys

prog_raw = sys.argv[1]
imports_raw = sys.argv[2] if len(sys.argv) > 2 else "{}"

try:
    prog = json.loads(prog_raw)
except Exception:
    print(prog_raw)
    raise SystemExit(0)

if not isinstance(prog, dict):
    print(prog_raw)
    raise SystemExit(0)

try:
    imports = json.loads(imports_raw) if imports_raw.strip() else {}
except Exception:
    imports = {}
if not isinstance(imports, dict):
    imports = {}

current = prog.get("imports")
if not isinstance(current, dict):
    current = {}

for k, v in imports.items():
    if isinstance(k, str) and isinstance(v, str) and k and v and k not in current:
        current[k] = v

prog["imports"] = current
print(json.dumps(prog, separators=(",", ":")))
PY
}

SOURCE_USING_IMPORTS_JSON="$(extract_using_imports_json_from_source "$IN")"
BASE_MIRBUILDER_IMPORTS_JSON="${HAKO_MIRBUILDER_IMPORTS-}"
if [ -z "$BASE_MIRBUILDER_IMPORTS_JSON" ]; then
  BASE_MIRBUILDER_IMPORTS_JSON='{}'
fi
MERGED_MIRBUILDER_IMPORTS_JSON="$(merge_import_maps_json "$BASE_MIRBUILDER_IMPORTS_JSON" "$SOURCE_USING_IMPORTS_JSON")"
export HAKO_MIRBUILDER_IMPORTS="$MERGED_MIRBUILDER_IMPORTS_JSON"

try_direct_emit_mir_json() {
  local out_path="$1"
  rm -f "$out_path" || true
  if ! HAKO_STAGEB_FUNC_SCAN="${HAKO_STAGEB_FUNC_SCAN:-}" \
       HAKO_JOINIR_STRICT="$STAGEB_JOINIR_STRICT" HAKO_JOINIR_PLANNER_REQUIRED="$STAGEB_JOINIR_PLANNER_REQUIRED" \
       HAKO_MIR_BUILDER_FUNCS="${HAKO_MIR_BUILDER_FUNCS:-}" \
       HAKO_MIR_BUILDER_CALL_RESOLVE="${HAKO_MIR_BUILDER_CALL_RESOLVE:-}" \
       NYASH_JSON_SCHEMA_V1=${NYASH_JSON_SCHEMA_V1:-1} \
       NYASH_MIR_UNIFIED_CALL=${NYASH_MIR_UNIFIED_CALL:-1} \
       "$NYASH_BIN" --emit-mir-json "$out_path" "$IN" >/dev/null 2>&1; then
    return 1
  fi
  if [ ! -s "$out_path" ]; then
    echo "[FAIL] direct MIR emit returned success without payload: $out_path" >&2
    return 1
  fi
  if ! grep -q '"functions"' "$out_path"; then
    echo "[FAIL] direct MIR emit produced non-MIR payload: $out_path" >&2
    return 1
  fi
  return 0
}

coerce_stageb_program_json_v0_result_kind() {
  local result_kind="${1-}"
  case "$result_kind" in
    stageb-fail|stageb-invalid)
      printf '%s' "$result_kind"
      return 0
      ;;
    *)
      echo "[FAIL] unexpected Stage-B Program(JSON) fallback kind: ${result_kind:-<empty>}" >&2
      return 1
      ;;
  esac
}

stageb_program_json_v0_mainline_only_fail_message() {
  local result_kind="$1"
  case "$result_kind" in
    stageb-invalid)
      printf '%s' "[FAIL] Stage-B output invalid under mainline-only mode (compat fallback disabled)"
      ;;
    stageb-fail)
      printf '%s' "[FAIL] Stage-B failed under mainline-only mode (compat fallback disabled)"
      ;;
  esac
}

stageb_program_json_v0_direct_emit_success_label() {
  local result_kind="$1"
  case "$result_kind" in
    stageb-invalid)
      printf '%s' "direct-emit-fallback"
      ;;
    stageb-fail)
      printf '%s' "direct-emit"
      ;;
  esac
}

stageb_program_json_v0_direct_emit_fail_message() {
  local result_kind="$1"
  case "$result_kind" in
    stageb-invalid)
      printf '%s' "[FAIL] Stage‑B output invalid and direct emit failed"
      ;;
    stageb-fail)
      printf '%s' "[FAIL] Stage-B and direct MIR emit both failed"
      ;;
  esac
}

STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE=""
STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE=""
STAGEB_PROGRAM_JSON_V0_CHILD_RC=""
STAGEB_PROGRAM_JSON_V0_EXTRACT_RC=""

cleanup_stageb_program_json_v0_diag_files() {
  rm -f "${STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE:-}" "${STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE:-}" 2>/dev/null || true
  STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE=""
  STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE=""
}

reset_stageb_program_json_v0_diag() {
  cleanup_stageb_program_json_v0_diag_files
  STAGEB_PROGRAM_JSON_V0_CHILD_RC=""
  STAGEB_PROGRAM_JSON_V0_EXTRACT_RC=""
}

stageb_program_json_v0_diag_has_literal() {
  local needle="$1" file
  for file in "${STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE:-}" "${STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE:-}"; do
    if [ -s "$file" ] && grep -F -q "$needle" "$file"; then
      return 0
    fi
  done
  return 1
}

stageb_program_json_v0_first_diag_line_containing() {
  local needle="$1" file line
  for file in "${STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE:-}" "${STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE:-}"; do
    if [ ! -s "$file" ]; then
      continue
    fi
    line="$(grep -F -m 1 "$needle" "$file" || true)"
    if [ -n "$line" ]; then
      printf '%s' "$line"
      return 0
    fi
  done
  return 1
}

stageb_program_json_v0_first_diag_line_matching() {
  local pattern="$1" file line
  for file in "${STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE:-}" "${STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE:-}"; do
    if [ ! -s "$file" ]; then
      continue
    fi
    line="$(grep -E -m 1 "$pattern" "$file" || true)"
    if [ -n "$line" ]; then
      printf '%s' "$line"
      return 0
    fi
  done
  return 1
}

classify_stageb_program_json_v0_failure() {
  if stageb_program_json_v0_diag_has_literal "VM keep/reference execution is not available in this build"; then
    printf '%s' "EnvironmentMissingVmReference"
    return 0
  fi
  if stageb_program_json_v0_diag_has_literal "[freeze:contract][hako_mirbuilder]"; then
    printf '%s' "HakoMirbuilderFreezeContract"
    return 0
  fi
  if stageb_program_json_v0_diag_has_literal "[freeze:contract]"; then
    printf '%s' "StageBFreezeContract"
    return 0
  fi
  if [ "${STAGEB_PROGRAM_JSON_V0_CHILD_RC:-}" != "0" ]; then
    printf '%s' "StageBChildExecutionFailed"
    return 0
  fi
  if [ "${STAGEB_PROGRAM_JSON_V0_EXTRACT_RC:-}" != "0" ]; then
    printf '%s' "StageBProgramJsonMissing"
    return 0
  fi
  printf '%s' "UnknownStageBProgramJsonFailure"
}

report_stageb_program_json_v0_mainline_only_failure_detail() {
  if [ "${HAKO_EMIT_MIR_MAINLINE_ONLY:-0}" != "1" ]; then
    return 0
  fi

  local failure_class first_freeze first_any_freeze first_env_error
  failure_class="$(classify_stageb_program_json_v0_failure)"

  echo "[stageb/program-json-v0:fail:detail] child_rc=${STAGEB_PROGRAM_JSON_V0_CHILD_RC:-unknown} extract_rc=${STAGEB_PROGRAM_JSON_V0_EXTRACT_RC:-unknown} input=$IN" >&2
  echo "[stageb/program-json-v0:fail:class] class=$failure_class" >&2

  first_env_error="$(stageb_program_json_v0_first_diag_line_containing "VM keep/reference execution is not available in this build" || true)"
  if [ -n "$first_env_error" ]; then
    echo "[stageb/program-json-v0:fail:environment] $first_env_error" >&2
  fi

  first_freeze="$(stageb_program_json_v0_first_diag_line_matching '\[freeze:contract\]\[hako_mirbuilder\]' || true)"
  if [ -n "$first_freeze" ]; then
    echo "[stageb/program-json-v0:fail:first-hako-mirbuilder-freeze] $first_freeze" >&2
  else
    first_any_freeze="$(stageb_program_json_v0_first_diag_line_matching '\[freeze:contract\]' || true)"
    if [ -n "$first_any_freeze" ]; then
      echo "[stageb/program-json-v0:fail:first-freeze] $first_any_freeze" >&2
    else
      echo "[stageb/program-json-v0:fail:first-freeze] <none>" >&2
    fi
  fi

  if [ -s "${STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE:-}" ]; then
    echo "[stageb/program-json-v0:fail:stderr-tail] Last 80 lines:" >&2
    tail -n 80 "$STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE" >&2 || true
  else
    echo "[stageb/program-json-v0:fail:stderr-tail] <empty>" >&2
  fi

  if [ -s "${STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE:-}" ]; then
    echo "[stageb/program-json-v0:fail:stdout-tail] Last 80 lines:" >&2
    tail -n 80 "$STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE" >&2 || true
  else
    echo "[stageb/program-json-v0:fail:stdout-tail] <empty>" >&2
  fi
}

exit_after_forced_direct_emit() {
  local out_path="$1"
  if try_direct_emit_mir_json "$out_path"; then
    echo "[OK] MIR JSON written (direct-emit-forced): $out_path"
    exit 0
  fi
  echo "[FAIL] direct MIR emit forced but failed" >&2
  exit 1
}

exit_after_stageb_program_json_v0_fallback_policy() {
  local result_kind out_path mainline_only_fail success_label direct_emit_fail
  result_kind="$(coerce_stageb_program_json_v0_result_kind "${1-}")" || exit 1
  out_path="$2"
  mainline_only_fail="$(stageb_program_json_v0_mainline_only_fail_message "$result_kind")"
  success_label="$(stageb_program_json_v0_direct_emit_success_label "$result_kind")"
  direct_emit_fail="$(stageb_program_json_v0_direct_emit_fail_message "$result_kind")"

  if [ "${HAKO_EMIT_MIR_MAINLINE_ONLY:-0}" = "1" ]; then
    echo "$mainline_only_fail" >&2
    report_stageb_program_json_v0_mainline_only_failure_detail
    cleanup_stageb_program_json_v0_diag_files
    exit 1
  fi
  if try_direct_emit_mir_json "$out_path"; then
    cleanup_stageb_program_json_v0_diag_files
    echo "[OK] MIR JSON written ($success_label): $out_path"
    exit 0
  fi
  echo "$direct_emit_fail" >&2
  cleanup_stageb_program_json_v0_diag_files
  exit 1
}

extract_loop_force_limit_from_program_json() {
  local prog_json="$1"
  printf '%s' "$prog_json" | grep -o '"type":"Int","value":[0-9]*' | head -1 | grep -o '[0-9]*$' || echo "10"
}

write_loop_force_jsonfrag_mir_json() {
  local limit="$1" out_path="$2"
  cat > "$out_path" <<'MIRJSON'
{
  "functions": [{
    "name": "main",
    "params": [],
    "locals": [],
    "blocks": [
      {
        "id": 0,
        "instructions": [
          {"op": "const", "dst": 1, "value": {"type": "i64", "value": 0}},
          {"op": "const", "dst": 2, "value": {"type": "i64", "value": LIMIT_PLACEHOLDER}},
          {"op": "jump", "target": 1}
        ]
      },
      {
        "id": 1,
        "instructions": [
          {"op": "phi", "dst": 6, "incoming": [[2, 0], [6, 2]]},
          {"op": "phi", "dst": 3, "incoming": [[1, 0], [5, 2]]},
          {"op": "compare", "operation": "<", "lhs": 3, "rhs": 6, "dst": 4},
          {"op": "branch", "cond": 4, "then": 2, "else": 3}
        ]
      },
      {
        "id": 2,
        "instructions": [
          {"op": "const", "dst": 10, "value": {"type": "i64", "value": 1}},
          {"op": "binop", "operation": "+", "lhs": 3, "rhs": 10, "dst": 5},
          {"op": "jump", "target": 1}
        ]
      },
      {
        "id": 3,
        "instructions": [
          {"op": "ret", "value": 3}
        ]
      }
    ]
  }]
}
MIRJSON
  sed -i "s/LIMIT_PLACEHOLDER/$limit/g" "$out_path"
}

# Explicit direct-emit mode (parity baseline)
if [ "${HAKO_EMIT_MIR_FORCE_DIRECT:-0}" = "1" ]; then
  exit_after_forced_direct_emit "$OUT"
fi

# 1) Stage‑B: Hako parser emits Program(JSON v0) to stdout
extract_program_json() {
  stageb_program_json_extract_from_stdin
}

emit_stageb_program_json_v0() {
  local raw_prog_json normalized_prog_json
  raw_prog_json="$(execute_stageb_program_json_v0_raw)" || return 1
  normalized_prog_json="$(coerce_stageb_program_json_v0_output "$raw_prog_json")" || return $?
  printf '%s' "$normalized_prog_json"
  return 0
}

execute_stageb_program_json_v0_raw() {
  local raw_stdout raw_stderr prog_json_out rc extract_rc
  raw_stdout=$(mktemp)
  raw_stderr=$(mktemp)
  set +e
  execute_stageb_program_json_v0_child_to_files "$raw_stdout" "$raw_stderr"
  rc=$?
  if [ "$rc" -eq 0 ]; then
    prog_json_out="$(extract_program_json < "$raw_stdout")"
    extract_rc=$?
  else
    prog_json_out=""
    extract_rc=1
  fi
  set -e
  rm -f "$raw_stdout" "$raw_stderr" 2>/dev/null || true

  if [ $rc -ne 0 ] || [ $extract_rc -ne 0 ] || [ -z "$prog_json_out" ]; then
    return 1
  fi
  printf '%s' "$prog_json_out"
  return 0
}

execute_stageb_program_json_v0_child_to_files() {
  local raw_stdout="$1" raw_stderr="$2"
  local program_json_tmp
  program_json_tmp=$(mktemp)

  # Program(JSON v0) is still an explicit compat/retire-target seam. Keep the
  # public CLI spelling behind tools/lib/program_json_v0_compat.sh, matching the
  # active phase29bq pin helpers, instead of requiring a vm-reference Stage-B
  # execution build for this source-to-Program boundary.
  if ! (cd "$ROOT" && \
        NYASH_JSON_ONLY=1 NYASH_DISABLE_NY_COMPILER=1 HAKO_DISABLE_NY_COMPILER=1 \
        NYASH_MIR_UNIFIED_CALL=1 \
        HAKO_JOINIR_STRICT="$STAGEB_JOINIR_STRICT" HAKO_JOINIR_PLANNER_REQUIRED="$STAGEB_JOINIR_PLANNER_REQUIRED" \
        HAKO_STAGEB_FUNC_SCAN="${HAKO_STAGEB_FUNC_SCAN:-}" \
        NYASH_PARSER_STAGE3=1 HAKO_PARSER_STAGE3=1 NYASH_PARSER_ALLOW_SEMICOLON=1 \
        NYASH_ENABLE_USING=${NYASH_ENABLE_USING:-1} HAKO_ENABLE_USING=${HAKO_ENABLE_USING:-1} \
        program_json_v0_compat_emit_to_file "$NYASH_BIN" "$program_json_tmp" "$IN") >"$raw_stdout" 2>"$raw_stderr"; then
    rm -f "$program_json_tmp" 2>/dev/null || true
    return 1
  fi

  if [ -s "$program_json_tmp" ]; then
    cat "$program_json_tmp" >>"$raw_stdout"
  fi
  rm -f "$program_json_tmp" 2>/dev/null || true
}

coerce_stageb_program_json_v0_output() {
  local prog_json_out="$1"
  if ! printf '%s' "$prog_json_out" | grep -q '"kind"\s*:\s*"Program"'; then
    return 2
  fi

  # Stage-B Program(JSON) may omit alias-less using entries in `imports`.
  # Merge source-derived using aliases so Program→MIR provider paths stay stable.
  prog_json_out="$(merge_program_json_imports "$prog_json_out" "$MERGED_MIRBUILDER_IMPORTS_JSON")"
  printf '%s' "$prog_json_out"
  return 0
}

load_stageb_program_json_v0() {
  local prog_json_out
  STAGEB_PROGRAM_JSON_V0_OUT=""
  STAGEB_PROGRAM_JSON_V0_RESULT_KIND=""
  reset_stageb_program_json_v0_diag

  STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE=$(mktemp)
  STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE=$(mktemp)

  set +e
  execute_stageb_program_json_v0_child_to_files "$STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE" "$STAGEB_PROGRAM_JSON_V0_RAW_STDERR_FILE"
  STAGEB_PROGRAM_JSON_V0_CHILD_RC=$?
  if [ "$STAGEB_PROGRAM_JSON_V0_CHILD_RC" -eq 0 ]; then
    prog_json_out="$(extract_program_json < "$STAGEB_PROGRAM_JSON_V0_RAW_STDOUT_FILE")"
    STAGEB_PROGRAM_JSON_V0_EXTRACT_RC=$?
  else
    prog_json_out=""
    STAGEB_PROGRAM_JSON_V0_EXTRACT_RC=1
  fi
  set -e

  if [ "$STAGEB_PROGRAM_JSON_V0_CHILD_RC" -ne 0 ] || [ "$STAGEB_PROGRAM_JSON_V0_EXTRACT_RC" -ne 0 ] || [ -z "$prog_json_out" ]; then
    STAGEB_PROGRAM_JSON_V0_RESULT_KIND="stageb-fail"
    return 1
  fi

  if ! prog_json_out="$(coerce_stageb_program_json_v0_output "$prog_json_out")"; then
    STAGEB_PROGRAM_JSON_V0_RESULT_KIND="stageb-invalid"
    return 1
  fi

  STAGEB_PROGRAM_JSON_V0_OUT="$prog_json_out"
  cleanup_stageb_program_json_v0_diag_files
  return 0
}
STAGEB_PROGRAM_JSON_V0_OUT=""
STAGEB_PROGRAM_JSON_V0_RESULT_KIND=""
if ! load_stageb_program_json_v0; then
  exit_after_stageb_program_json_v0_fallback_policy "$STAGEB_PROGRAM_JSON_V0_RESULT_KIND" "$OUT"
fi
PROG_JSON_OUT="$STAGEB_PROGRAM_JSON_V0_OUT"

# The VM-only Program(JSON) builders have retired. Keep the explicit
# JSON-fragment diagnostic and fail closed for the old builder routes.
if [ "${HAKO_MIR_BUILDER_LOOP_FORCE_JSONFRAG:-0}" = "1" ]; then
  limit="$(extract_loop_force_limit_from_program_json "$PROG_JSON_OUT")"
  write_loop_force_jsonfrag_mir_json "$limit" "$OUT"
  echo "[OK] MIR JSON written (provider-force-jsonfrag): $OUT"
  exit 0
fi

if [ "${HAKO_SELFHOST_BUILDER_FIRST:-1}" = "1" ] && [ "${HAKO_SELFHOST_NO_DELEGATE:-0}" = "1" ]; then
  echo "[FAIL] selfhost-first failed and delegate disabled" >&2
fi
echo "[FAIL] Program→MIR helper routes failed (retired VM builders)" >&2
exit 1
