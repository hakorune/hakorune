#!/usr/bin/env python3
"""Physical emitter evidence for invocation-local settings, not source admission."""
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

const = {"op": "const", "dst": 1, "value": {"type": "i64", "value": 30}}
ret = {"op": "ret", "value": 1}
ops = [const, {"op": "newbox", "dst": 2, "type": "User", "args": []},
       {"op": "field_set", "box": 2, "field": "value", "value": 1},
       {"op": "field_get", "box": 2, "field": "value", "dst": 3},
       {"op": "newbox", "dst": 4, "type": "ArrayBox", "args": []}, ret]
body = {"functions": [{"name": "main", "params": [], "metadata": {
    "same_module_function_definitions": [
        {"target_symbol": "nested", "definition_kind": "same_module_function"}]},
    "blocks": [{"id": 0, "instructions": ops}]},
    {"name": "nested", "params": [], "metadata": {},
     "blocks": [{"id": 0, "instructions": ops}]}],
    "typed_object_plans": [{"box_name": "User", "type_id": 11, "field_count": 1,
        "fields": [{"name": "value", "storage": "i64", "slot": 0}]}]}
# Existing physical get contract: both walkers must use captured array mode.
ops.insert(5, {"op": "mir_call", "dst": 5, "mir_call": {"callee": {
    "type": "Method", "box_name": "ArrayBox", "method": "get", "receiver": 4}, "args": [1]}})
for fn in body["functions"]:
    fn["metadata"]["lowering_plan"] = [dict(block=0, instruction_index=5,
        source="generic_method_routes", source_route_id="generic_method.get",
        proof="core_method_contract_manifest", route_proof="get_surface_policy",
        core_op="ArrayGet", route_kind="array_slot_load_any", tier="DirectAbi",
        symbol="nyash.array.slot_load_hi", receiver_origin_box="ArrayBox",
        receiver_value=4, key_value=1, arity=1, value_demand="read_ref")]
    fn["metadata"]["direct_array_access_plans"] = [dict(block=0, instruction_index=5,
        route_id="direct_array.access", op="load", array_kind="DirectArrayI64",
        element_type="i64", route="direct_array_i64_load", bounds_policy="checked",
        proof_kind="exact_front_contract", proof_ids=["exact_front_contract"],
        fallback_policy="allow_checked", cfg_shape="checked_branching",
        store_semantics="not_store", receiver_value=4, index_value=1, result_value=5)]
    fn["metadata"]["route_decisions"] = [
        dict(block=0, instruction_index=index, source_plan_kind="TypedObjectExactSlotRoute",
             semantic_op=op, field_id="value", receiver_box_name="User", selected_slot=0,
             selected_storage="i64", selected_lowering_form="native_direct",
             selected_bridge_symbol=symbol)
        for index, op, symbol in [
            (2, "FieldSet", "nyash.object.exact_slot_set_i64_hii"),
            (3, "FieldGet", "nyash.object.exact_slot_get_i64_hii"),
        ]
    ]
cases = list(itertools.product(("", "direct_slot_exact", "single_thread_exact"),
                               ("", "direct_array_i64_exact")))
cases += [(None, None), ("unknown", "unknown")]
with tempfile.TemporaryDirectory(prefix="hakorune-config-") as directory:
    work = Path(directory)
    source = work / "input.json"
    source.write_text(json.dumps(body))
    for index, (typed, array) in enumerate(cases):
        env = dict(os.environ, HAKO_BACKEND_COMPILE_RECIPE="pure-first",
                   HAKO_BACKEND_COMPAT_REPLAY="none")
        for name, value in zip(("HAKO_TYPED_OBJECT_STORE", "HAKO_ARRAY_SLOT_STORE"), (typed, array)):
            if value is None:
                env.pop(name, None)
            else:
                env[name] = value
        flags = int(typed == "direct_slot_exact") + 2 * int(array == "direct_array_i64_exact")
        obj, llvm = work / f"{index}.o", work / f"{index}.ll"
        result = subprocess.run([sys.argv[1], str(source), str(obj), str(llvm)],
                                env=env, text=True, capture_output=True)
        assert result.returncode == 0, (index, result.stdout, result.stderr)
        assert result.stdout.strip() == f"0 {flags}", result
        ir = llvm.read_text()
        assert obj.exists()
        calls = [line for line in ir.splitlines() if "call " in line]
        joined = "\n".join(calls)
        assert ('@"nyash.runtime.require_backend_modes_i"' in joined) == bool(flags)
        if flags:
            assert f'@"nyash.runtime.require_backend_modes_i"(i64 {flags})' in joined
        birth = 'nyash.array.direct_i64.birth_h' if array == "direct_array_i64_exact" else 'nyash.array.birth_h'
        assert joined.count('@"' + birth + '"') == 2
        assert ir.count("%direct_array_i64_get_base_0_5 = ") == (2 if array == "direct_array_i64_exact" else 0)
        direct = typed == "direct_slot_exact"
        assert joined.count('@"nyash.object.exact_slot_set_i64_hii"') == (1 if direct else 2)
        assert joined.count('@"nyash.object.exact_slot_get_i64_hii"') == (1 if direct else 2)
        assert ir.count("%direct_slot_payload_ptr_0_") == (4 if direct else 0)
        assert joined.count('call void @llvm.trap()') >= (1 if direct else 2)
        print(index, typed, array, "ok")

    field = body["typed_object_plans"][0]["fields"][0]
    for storage, op_symbols in [
        ("i32", ("nyash.object.field_set_i64_hii", "nyash.object.field_get_i64_hii")),
        ("u16", ("nyash.object.field_set_u64_hiu", "nyash.object.field_get_u64_hii")),
        ("handle", ("nyash.object.exact_slot_set_handle_hii", "nyash.object.exact_slot_get_handle_hii")),
    ]:
        field["storage"] = storage
        for fn in body["functions"]:
            for row, symbol in zip(fn["metadata"]["route_decisions"], op_symbols):
                row.update(selected_storage=storage, selected_bridge_symbol=symbol,
                           selected_lowering_form="exact_helper_bridge")
        source.write_text(json.dumps(body))
        obj, llvm = work / f"{storage}.o", work / f"{storage}.ll"
        result = subprocess.run([sys.argv[1], str(source), str(obj), str(llvm)],
                                env=env, text=True, capture_output=True)
        assert result.returncode == 0, (storage, result.stdout, result.stderr)
        ir = llvm.read_text()
        calls = "\n".join(line for line in ir.splitlines() if "call " in line)
        assert all(calls.count(f'@"{symbol}"') == 2 for symbol in op_symbols)
        assert calls.count("call void @llvm.trap()") >= 2
        print(storage, "checked bridges in both emitters")

    for fn in body["functions"]:
        del fn["metadata"]["route_decisions"]
    for storage, expected in [("i64", 0), ("handle", 0), ("u16", 1)]:
        field["storage"] = storage
        source.write_text(json.dumps(body))
        obj, llvm = work / f"missing-{storage}.o", work / f"missing-{storage}.ll"
        result = subprocess.run([sys.argv[1], str(source), str(obj), str(llvm)],
                                env=env | {"NYASH_LLVM_ROUTE_TRACE": "1"},
                                text=True, capture_output=True)
        assert result.returncode == expected, (storage, result.stdout, result.stderr)
        if expected:
            assert not obj.exists()
            assert "first_inst=2 first_op=field_set" in result.stderr, result.stderr
            assert "reason=module_generic_body_emit_failed" in result.stderr, result.stderr
        else:
            ir = llvm.read_text()
            assert ir.count('call void @"nyash.object.field_set_hii"') == 2
            assert ir.count('call i64 @"nyash.object.field_get_hii"') == 2
        print(storage, "missing row checked")

    standalone = {**body, "functions": [body["functions"][0].copy()]}
    standalone["functions"][0]["metadata"] = {
        key: value for key, value in body["functions"][0]["metadata"].items()
        if key != "same_module_function_definitions"
    }
    source.write_text(json.dumps(standalone))
    obj, llvm = work / "generic-missing-u16.o", work / "generic-missing-u16.ll"
    result = subprocess.run([sys.argv[1], str(source), str(obj), str(llvm)],
                            env=env, text=True, capture_output=True)
    assert result.returncode == 1 and not obj.exists(), result
    assert "typed_object_field_set_plan_missing" in result.stderr, result.stderr
    print("u16 missing row checked in standalone generic emitter")

    # Direct-core negative witnesses, not public/source admission positives.
    # Both unsupported lowering and failed object emission must stop locally.
    marker = work / "harness-called"
    compiler = work / "fake-compiler"
    compiler.write_text(f"#!{sys.executable}\nimport pathlib, sys\n"
        f"pathlib.Path({str(marker)!r}).write_text('called')\n"
        "pathlib.Path(sys.argv[sys.argv.index('--out') + 1]).write_text('object')\n")
    compiler.chmod(0o755)
    tool_markers = []
    tools = {}
    for name in ["opt", "llc"]:
        tool_marker = work / (name + "-called")
        tool_markers.append(tool_marker)
        tool = work / name
        tool.write_text(f"#!{sys.executable}\nimport pathlib, shutil, sys\n"
            f"pathlib.Path({str(tool_marker)!r}).write_text('called')\n" +
            ("sys.exit(1)\n" if name == "llc" else
             "out = sys.argv.index('-o')\nshutil.copyfile(sys.argv[-1], sys.argv[out + 1])\n"))
        tool.chmod(0o755)
        tools[name] = str(tool)
    for label, instructions in [
            ("unsupported", [const, {"op": "newbox", "dst": 2, "type": "UnsupportedReplayBox", "args": []}, ret]),
            ("emitter-failed", [const, ret])]:
        source.write_text(json.dumps({"functions": [{"name": "main", "params": [],
            "blocks": [{"id": 0, "instructions": instructions}]}]}))
        messages = []
        for replay in ["none", "harness"]:
            for path in tool_markers:
                path.unlink(missing_ok=True)
            obj, llvm = work / f"{label}-{replay}.o", work / f"{label}-{replay}.ll"
            env = dict(os.environ, HAKO_BACKEND_COMPILE_RECIPE="pure-first",
                HAKO_BACKEND_COMPAT_REPLAY=replay, HAKO_CAPI_TM="0",
                NYASH_LLVM_ROUTE_TRACE="1", NYASH_NY_LLVM_COMPILER=str(compiler),
                NYASH_NY_LLVM_OPT_TOOL=tools["opt"], NYASH_NY_LLVM_LLC_TOOL=tools["llc"],
                NYASH_LLVM_OPT_LEVEL="0")
            result = subprocess.run([sys.argv[1], str(source), str(obj), str(llvm)],
                                    env=env, text=True, capture_output=True)
            assert result.returncode != 0, (label, replay, result)
            assert not marker.exists() and not obj.exists(), (label, replay, result)
            assert "[llvm-route/replay] lane=none" in result.stderr, result.stderr
            assert "lane=harness" not in result.stderr and "stage=child" not in result.stderr
            diagnostic = [line for line in result.stderr.splitlines()
                          if "unsupported pure shape for current backend recipe" in line]
            assert diagnostic, result.stderr
            messages.append(diagnostic)
            if label == "emitter-failed":
                assert all(path.exists() for path in tool_markers), result.stderr
        assert messages[0] == messages[1], (label, messages)
        print(label, "same unsupported terminal; no automatic child replay")
