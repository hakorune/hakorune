#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="dynamic-v2-checked-callout-physicalizer"
BASE="$ROOT_DIR/crates/nyash-llvm-compiler/src/link_driver/static_artifact_publication/selected_dynamic_fixture.json"
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/$TAG.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT
# Build the FFI library into this run's own directory and name it explicitly:
# a copy left next to target/release/hakorune would become that compiler's tool.
FFI="$TMP_DIR/ffi/libhako_llvmc_ffi.so"

if [[ ! -f "$BASE" ]]; then
  echo "[$TAG] missing fixture: ${BASE#$ROOT_DIR/}" >&2
  exit 1
fi

bash "$ROOT_DIR/tools/build_hako_llvmc_ffi.sh" --out-dir "$TMP_DIR/ffi" >/dev/null

python3 - "$BASE" "$TMP_DIR" <<'PY'
import copy
import json
from pathlib import Path
import sys

base_path, output = map(Path, sys.argv[1:])
data = json.loads(base_path.read_text(encoding="utf-8"))
launch, function = data["functions"]
receipt = "a_prime_i64_physical_receipt"
admission = "dynamic_v2_aot_call_admission_v2"


def write(name, value):
    (output / f"{name}.json").write_text(json.dumps(value), encoding="utf-8")


def variant(name):
    value = copy.deepcopy(data)
    variants[name] = value
    return value["functions"]


variants = {"valid": data}
variant("invalid")[1]["metadata"][admission]["calls"][1]["wire_revision"] = 99
marked_launch, unmarked_helper = variant("invalid_launch")
marked_launch["metadata"], unmarked_helper["metadata"] = unmarked_helper["metadata"], {}
variant("invalid_arity")[1]["params"] = [0, 1, 2]
variant("renamed")[1]["name"] = "Renamed.Scan$predicate/4"
variant("unsafe_helper_symbol")[1]["name"] = 'Invalid"Symbol'
variant("nul_helper_symbol")[1]["name"] = "Invalid\0Symbol"
variant("invalid_duplicate_helper").append(copy.deepcopy(function))
variant("invalid_duplicate_launch").append(dict(launch, name="ny_main"))
del variant("invalid_missing_launch")[0]
variant("invalid_nonzero_launch")[0]["params"] = [0]
variant("invalid_physical")[1]["metadata"][admission]["calls"][0]["source_block"] = 9
variant("invalid_edge_target")[1]["blocks"][4]["instructions"][-1]["target"] = 99
del variant("receipt_only")[1]["metadata"][admission]
del variant("admission_only")[1]["metadata"][receipt]
variant("duplicate_params")[1]["params"] = [0, 1, 1, 3]
variant("negative_param")[1]["params"] = [0, 1, -2, 3]
variant("wrong_end_lease")[1]["blocks"][4]["instructions"][2]["lease_slot"] = 1


# Move site 1's result to the successor of its Normal landing. Update the
# dependent jump, merge Phi, and metadata so SSA and the declared position
# agree. Only the relation to the call's actual Normal landing is wrong.
helper = variant("result_outside_normal_landing")[1]
blocks = helper["blocks"]
metadata = helper["metadata"][admission]
result = blocks[4]["instructions"].pop(0)
blocks[4]["instructions"][-1]["target"] = 7
blocks.append({"id": 7, "instructions": [result, {"op": "jump", "target": 1}]})
blocks[1]["instructions"][0]["incoming"][0][1] = 7
metadata["calls"][1]["normal_result_block"] = 7
metadata["end_facts"][0]["instruction_index"] -= 1

# Keep the result in its Normal landing and update both declared indices.
# An earlier non-Phi makes the otherwise consistent projection invalid.
helper = variant("result_after_non_phi")[1]
helper["blocks"][4]["instructions"].insert(
    0, {"op": "const", "dst": 24, "value": {"type": "i64", "value": 0}})
metadata = helper["metadata"][admission]
metadata["calls"][1]["normal_result_index"] += 1
metadata["end_facts"][0]["instruction_index"] += 1

helper = variant("missing_normal_result")[1]
helper["blocks"][4]["instructions"].pop(0)
helper["metadata"][admission]["end_facts"][0]["instruction_index"] -= 1

helper = variant("duplicate_normal_result")[1]
instructions = helper["blocks"][4]["instructions"]
instructions.insert(1, copy.deepcopy(instructions[0]))
helper["metadata"][admission]["end_facts"][0]["instruction_index"] += 1

variant("extra_landing_edge")[1]["blocks"][1]["instructions"][-1] = {
    "op": "jump", "target": 4,
}
helper = variant("same_normal_and_fault")[1]
helper["blocks"][0]["instructions"][0]["fault"] = 2
helper["metadata"][admission]["calls"][0]["fault_landing"] = 2
variant("duplicate_site")[1]["metadata"][admission]["calls"][1]["site_id"] = 0
variant("wrong_effect")[1]["blocks"][0]["instructions"][0]["effects"] = 32
variant("zero_domain")[1]["metadata"][admission]["plan_stamp"]["compiler_domain"] = 0
variant("zero_invocation_ordinal")[1]["metadata"][admission]["plan_stamp"]["invocation_ordinal"] = 0
variant("wrong_site_one_shape")[1]["metadata"][admission]["calls"][1]["normal_shape"] = "end_authorized_handle"
variant("wrong_formal_role")[1]["metadata"][admission]["formal_parameters"][1]["role"] = "src"

for name, value in variants.items():
    write(name, value)
write("ordinary", {
    "kind": "MIR",
    "schema_version": "1.0",
    "metadata": {"extern_c": []},
    "functions": [{
        "name": "ny_main",
        "blocks": [{"id": 0, "instructions": [
            {"op": "const", "dst": 1, "value": {"type": "i64", "value": 0}},
            {"op": "ret", "value": 1},
        ]}],
    }],
})
PY

python3 - "$FFI" "$TMP_DIR" <<'PY'
import ctypes
import os
from pathlib import Path
import sys

ffi_path, tmp_dir = sys.argv[1:]
lib = ctypes.CDLL(ffi_path)
compile_fn = lib.hako_llvmc_compile_json_pure_first
compile_fn.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
compile_fn.restype = ctypes.c_int

for name in ("valid", "renamed"):
    json_path = Path(tmp_dir) / f"{name}.json"
    obj_path = json_path.with_suffix(".o")
    error = ctypes.c_void_p()
    result = compile_fn(os.fsencode(json_path), os.fsencode(obj_path), ctypes.byref(error))
    if result != 0 or not obj_path.is_file():
        message = ctypes.cast(error, ctypes.c_char_p).value.decode() if error.value else "(no error)"
        raise SystemExit(f"positive C1 physicalization failed for {name}: rc={result}: {message}")
PY

if ! nm -u "$TMP_DIR/valid.o" | grep -Fq 'hako.text.scan.substring.v1'; then
  echo "[$TAG] positive object is missing substring entry" >&2
  exit 1
fi
if ! nm -u "$TMP_DIR/valid.o" | grep -Fq 'hako.text.scan.index_of.v1'; then
  echo "[$TAG] positive object is missing indexOf entry" >&2
  exit 1
fi
if ! nm -u "$TMP_DIR/valid.o" | grep -Fq 'nyrt_dynamic_v2_lease_consume_end_authorized_v1'; then
  echo "[$TAG] positive object is missing the sole lease C ABI consumer" >&2
  exit 1
fi
if [[ "$(nm -g --defined-only "$TMP_DIR/valid.o" | grep -Fc 'hako_dynamic_v2_static_artifact_descriptor_v1')" -ne 1 ]]; then
  echo "[$TAG] positive object must define one artifact descriptor" >&2
  exit 1
fi
if [[ "$(readelf -W -S "$TMP_DIR/valid.o" | grep -Fc '.hako_dynamic_v2_descriptor')" -ne 1 ]]; then
  echo "[$TAG] positive object must retain one artifact descriptor section" >&2
  exit 1
fi
if ! nm -g --defined-only "$TMP_DIR/valid.o" | grep -Fq 'ParserScanLoopBox.skip_while/4'; then
  echo "[$TAG] positive object must define the selected helper symbol" >&2
  exit 1
fi
if [[ "$(nm -g --defined-only "$TMP_DIR/valid.o" | grep -Fc 'ny_main')" -ne 1 ]]; then
  echo "[$TAG] selected object must define exactly one runtime ny_main launch" >&2
  exit 1
fi
if [[ "$(nm -g --defined-only "$TMP_DIR/valid.o" | grep -Fc 'ParserScanLoopBox.skip_while/4')" -ne 1 ]]; then
  echo "[$TAG] selected object must define exactly one selected helper" >&2
  exit 1
fi

if [[ "$(nm -g --defined-only "$TMP_DIR/renamed.o" | grep -Fc 'Renamed.Scan$predicate/4')" -ne 1 ]]; then
  echo "[$TAG] renamed object must define the exact helper symbol once" >&2
  exit 1
fi

python3 - "$FFI" "$TMP_DIR/ordinary.json" "$TMP_DIR/ordinary.o" <<'PY'
import ctypes
import os
import sys

ffi_path, json_path, obj_path = sys.argv[1:]
lib = ctypes.CDLL(ffi_path)
compile_fn = lib.hako_llvmc_compile_json_pure_first
compile_fn.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
compile_fn.restype = ctypes.c_int
error = ctypes.c_void_p()
result = compile_fn(json_path.encode(), obj_path.encode(), ctypes.byref(error))
if result != 0 or not os.path.exists(obj_path):
    message = ctypes.cast(error, ctypes.c_char_p).value.decode() if error.value else "(no error)"
    raise SystemExit(f"ordinary C1 physicalization failed: rc={result}: {message}")
PY
if nm -g --defined-only "$TMP_DIR/ordinary.o" | grep -Fq 'hako_dynamic_v2_static_artifact_descriptor_v1'; then
  echo "[$TAG] ordinary object unexpectedly defines a Dynamic V2 descriptor" >&2
  exit 1
fi
if readelf -W -S "$TMP_DIR/ordinary.o" | grep -Fq '.hako_dynamic_v2_descriptor'; then
  echo "[$TAG] ordinary object unexpectedly retains a Dynamic V2 descriptor section" >&2
  exit 1
fi

if ! python3 - "$FFI" "$TMP_DIR/invalid.json" "$TMP_DIR/invalid.o" <<'PY'
import ctypes
import os
import sys

ffi_path, json_path, obj_path = sys.argv[1:]
lib = ctypes.CDLL(ffi_path)
compile_fn = lib.hako_llvmc_compile_json_pure_first
compile_fn.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
compile_fn.restype = ctypes.c_int
error = ctypes.c_void_p()
result = compile_fn(json_path.encode(), obj_path.encode(), ctypes.byref(error))
if result == 0 or os.path.exists(obj_path):
    raise SystemExit("negative C1 physicalization unexpectedly succeeded")
PY
then
  echo "[$TAG] negative metadata drift was accepted" >&2
  exit 1
fi

for negative in \
  invalid_launch invalid_arity unsafe_helper_symbol nul_helper_symbol invalid_duplicate_helper \
  invalid_duplicate_launch invalid_missing_launch invalid_nonzero_launch invalid_physical \
  invalid_edge_target receipt_only admission_only duplicate_params negative_param wrong_end_lease; do
  if ! python3 - "$FFI" "$TMP_DIR/${negative}.json" "$TMP_DIR/${negative}.o" <<'PY'
import ctypes
import os
import sys

ffi_path, json_path, obj_path = sys.argv[1:]
lib = ctypes.CDLL(ffi_path)
compile_fn = lib.hako_llvmc_compile_json_pure_first
compile_fn.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
compile_fn.restype = ctypes.c_int
error = ctypes.c_void_p()
result = compile_fn(json_path.encode(), obj_path.encode(), ctypes.byref(error))
if result == 0 or os.path.exists(obj_path):
    raise SystemExit("negative dual-identity fixture unexpectedly succeeded")
PY
  then
    echo "[$TAG] negative dual-identity fixture was accepted: ${negative}" >&2
    exit 1
  fi
done

python3 - "$FFI" "$TMP_DIR" <<'PY'
import ctypes
import os
from pathlib import Path
import sys

ffi_path, temp_dir = sys.argv[1:]
lib = ctypes.CDLL(ffi_path)
compile_fn = lib.hako_llvmc_compile_json_pure_first
compile_fn.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
compile_fn.restype = ctypes.c_int
lib.hako_mem_free.argtypes = [ctypes.c_void_p]
lib.hako_mem_free.restype = None
expected = "selected Dynamic CheckedCallOut projection is missing or inconsistent"

for name in (
    "result_outside_normal_landing", "result_after_non_phi",
    "missing_normal_result", "duplicate_normal_result", "extra_landing_edge",
    "same_normal_and_fault", "duplicate_site", "wrong_effect",
    "zero_domain", "zero_invocation_ordinal", "wrong_site_one_shape", "wrong_formal_role",
):
    source = Path(temp_dir) / f"{name}.json"
    output = source.with_suffix(".o")
    error = ctypes.c_void_p()
    status = compile_fn(os.fsencode(source), os.fsencode(output), ctypes.byref(error))
    message = ctypes.string_at(error.value).decode(errors="replace") if error.value else ""
    if error.value:
        lib.hako_mem_free(error)
    if status == 0 or message != expected or output.exists():
        raise SystemExit(f"{name}: exit={status}, object={output.exists()}, error={message!r}")
    print(f"{name}: {message} (no object)")
PY

echo "[$TAG] PASS"
