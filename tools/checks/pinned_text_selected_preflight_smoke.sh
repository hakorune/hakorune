#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="pinned-text-selected-preflight-smoke"
TEMP_DIR="$(mktemp -d /tmp/hako-pinned-text-preflight.XXXXXX)"
trap 'rm -rf -- "$TEMP_DIR"' EXIT

bash "$ROOT_DIR/tools/build_hako_llvmc_ffi.sh" >/dev/null
"${CC:-cc}" \
  -I"$ROOT_DIR/plugins/nyash-json-plugin/c/yyjson" \
  -o "$TEMP_DIR/verifier-negative" \
  "$ROOT_DIR/lang/c-abi/tests/pinned_text_selected_verifier_test.c" \
  "$ROOT_DIR/lang/c-abi/shims/hako_aot.c" \
  "$ROOT_DIR/lang/c-abi/shims/hako_json_v1.c" \
  "$ROOT_DIR/plugins/nyash-json-plugin/c/yyjson/yyjson.c"
"$TEMP_DIR/verifier-negative"
"${CC:-cc}" \
  -I"$ROOT_DIR/plugins/nyash-json-plugin/c/yyjson" \
  -o "$TEMP_DIR/final-module-closure" \
  "$ROOT_DIR/lang/c-abi/tests/pinned_text_final_module_closure_test.c" \
  "$ROOT_DIR/lang/c-abi/shims/hako_aot.c" \
  "$ROOT_DIR/lang/c-abi/shims/hako_json_v1.c" \
  "$ROOT_DIR/plugins/nyash-json-plugin/c/yyjson/yyjson.c"
"$TEMP_DIR/final-module-closure"

ROOT_DIR="$ROOT_DIR" TEMP_DIR="$TEMP_DIR" python3 - <<'PY'
import copy
import ctypes
import json
import os
from pathlib import Path

root = Path(os.environ["ROOT_DIR"])
work = Path(os.environ["TEMP_DIR"])
shim = ctypes.CDLL(str(root / "target/release/libhako_llvmc_ffi.so"))


class PhysicalOptions(ctypes.Structure):
    # hako_llvmc_physical_contract_v1 from hako_llvmc_ffi.h.
    _fields_ = [
        (name, ctypes.c_uint32)
        for name in ("revision", "byte_size", "ingress_profile", "flags")
    ] + [
        (name, ctypes.c_char_p)
        for name in ("compile_recipe", "compat_replay", "opt_level",
                     "opt_tool_path", "llc_tool_path", "llc_flags", "llvmc_path")
    ]


compile_json = shim.hako_llvmc_compile_json_with_options_v1
compile_json.argtypes = [ctypes.c_char_p, ctypes.c_char_p,
                         ctypes.POINTER(PhysicalOptions), ctypes.POINTER(ctypes.c_void_p)]
compile_json.restype = ctypes.c_int
shim.hako_mem_free.argtypes = [ctypes.c_void_p]
shim.hako_mem_free.restype = None
options = PhysicalOptions(1, ctypes.sizeof(PhysicalOptions), 1, 0, b"pure-first", b"none", b"1")

# Direct wire for the C consumer. The selected shape uses two (slot,
# generation) pairs and three text plans, with a Finish on each return.
owner = {"compilation_brand": 1, "slot": 1}
target = {
    "profile_id": "nyrt-text-residence-ptr64-as0-v1",
    "triple": "x86_64-pc-linux-gnu",
    "data_layout": "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128",
}
frame_header = {"contract_id": "hako.pinned_text_backend_frame@2", "schema_revision": 2}
frame = dict(frame_header, owner=owner, invocation_ordinal=1, source_logical_arity=2,
             receiver_lane_count=0, physical_formal_lane_count=4,
             physical_callable_lane_count=4, exact_text_root_count=2,
             plan_stamp=1, plan_count=3, residence={
                 "abi_revision": "text-formal-residence-v1", "frame_revision": 1,
                 "header_size": 32, "root_row_size": 16, "header_alignment": 8,
                 "root_row_alignment": 8, "max_root_count": 1024,
                 "max_frame_bytes": 65536, "derived_frame_size": 64,
             }, target=dict(target, little_endian=True, address_space_zero_pointer_width=64,
                            address_space_zero_abi_alignment=8, max_root_count=1024,
                            max_private_frame_bytes=65536,
                            residence_abi_revision="text-formal-residence-v1",
                            consumer_abi_revision="hako-llvmc-pure-first-v2",
                            object_emitter={
                                "llvm_c_api_abi_revision": "llvm-c-api-18-v1",
                                "cpu": "", "features": "", "codegen_opt_level": 3,
                                "relocation_model": 0, "code_model": 0,
                            }))
carrier = {
    "contract_id": "hako.pinned_text_residence_carrier@1", "schema_revision": 1,
    "frame_contract": frame_header, "owner": owner, "invocation_ordinal": 1,
    "target": target, "residence_abi_revision": "text-formal-residence-v1",
    "plan_stamp": 1, "enter": {"source": 0, "normal": 1, "trap": 2},
    "finish_obligation": "finish_every_explicit_normal_return",
    "normal_exit_count": 2, "finish_sites": [3, 4],
    "roots": [
        {"frame_row": row, "logical_ordinal": row,
         "source_binding": {"owner": owner, "binding_id": row + 1},
         "slot_lane": 2 * row, "generation_lane": 2 * row + 1}
        for row in range(2)
    ],
}


def lifecycle(op, **edges):
    return dict(op=f"pinned_text_residence_{op}", owner=owner, plan_stamp=1, **edges)


def plan(index, dst, kind, **operands):
    return dict(op="pinned_text_op", plan=index, dst=dst, plan_stamp=1,
                access=dict(kind=kind, **operands))


def block(index, *instructions):
    return dict(id=index, instructions=list(instructions))


document = {"functions": [{
    "name": "pinned_text_smoke",
    "entry_block": 0,
    "params": [10, 11, 12, 13],
    "metadata": {"pinned_text_backend_frame_v1": frame,
                 "pinned_text_residence_carrier_v1": carrier},
    "blocks": [
        block(0, lifecycle("enter", normal=1, trap=2)),
        block(1, {"op": "const", "dst": 29, "value": {"type": "i64", "value": 0}},
              plan(0, 31, "byte_len", root=0),
              {"op": "compare", "operation": ">", "lhs": 31, "rhs": 29, "dst": 34},
              {"op": "branch", "cond": 34, "then": 5, "else": 4}),
        block(2, lifecycle("trap")),
        block(3, lifecycle("finish"), {"op": "ret", "value": 31}),
        block(4, lifecycle("finish"), {"op": "ret", "value": 29}),
        block(5, {"op": "binop", "operation": "+", "dst": 30, "lhs": 29, "rhs": 29},
              plan(1, 32, "utf8_width_at", root=0, byte_offset=30),
              plan(2, 33, "utf8_scalar_slice_eq_whole_text",
                   lhs_root=0, lhs_byte_offset=30, lhs_width=32, rhs_root=1),
              {"op": "branch", "cond": 33, "then": 3, "else": 4}),
    ],
}]}


def invoke(name, value):
    source, output = work / f"{name}.json", work / f"{name}.o"
    source.write_text(json.dumps(value), encoding="utf-8")
    error = ctypes.c_void_p()
    rc = compile_json(os.fsencode(source), os.fsencode(output),
                      ctypes.byref(options), ctypes.byref(error))
    message = ctypes.string_at(error.value).decode(errors="replace") if error.value else ""
    if error.value:
        shim.hako_mem_free(error)
    return rc, message, output


rc, message, output = invoke("valid", document)
if rc or message or not output.is_file() or output.read_bytes()[:4] != b"\x7fELF":
    raise SystemExit(f"valid: selected object emission failed (exit {rc}): {message}")
print(f"valid: selected object emitted ({output.stat().st_size} bytes)")

for case, reason in (
    ("missing-carrier", "pinned Text selected frame/carrier metadata is missing"),
    ("missing-finish", "pinned Text selected Return coverage mismatch"),
    ("wrong-root-mapping", "pinned Text residence carrier root mapping mismatch"),
    ("trap-finish", "pinned Text residence carrier has trap Finish"),
):
    changed = copy.deepcopy(document)
    function = changed["functions"][0]
    if case == "missing-carrier":
        del function["metadata"]["pinned_text_residence_carrier_v1"]
    elif case == "missing-finish":
        del function["blocks"][3]["instructions"][0]
    elif case == "wrong-root-mapping":
        function["metadata"]["pinned_text_residence_carrier_v1"]["roots"][0]["frame_row"] = 1
    else:
        function["metadata"]["pinned_text_residence_carrier_v1"]["finish_sites"][0] = 2
    rc, message, output = invoke(case, changed)
    if rc == 0 or reason not in message or output.exists():
        raise SystemExit(f"{case}: unexpected result (exit {rc}, object {output.exists()}): {message}")
    print(f"{case}: {message} (no object)")
PY
echo "[$TAG] ok (independent C verifiers and public selected object smoke)"
