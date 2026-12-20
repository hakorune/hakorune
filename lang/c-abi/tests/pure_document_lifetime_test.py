#!/usr/bin/env python3
"""Run the instrumented/ASan C driver; optional source-issued Dynamic body.

No source admission is inferred from the synthetic ABI rejection cases.
"""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from published_lifecycle_v4_test_support import run as run_link

const = {"op": "const", "dst": 1, "value": {"type": "i64", "value": 30}}
ret = {"op": "ret", "value": 1}
call = {"op": "mir_call", "mir_call": {
    "callee": {"type": "Global", "name": "anchor"}, "args": []}}
body = {"functions": [
    {"name": "main", "params": [], "metadata": {"same_module_function_definitions": [
        {"target_symbol": "anchor", "definition_kind": "same_module_function"}]},
     "blocks": [{"id": 0, "instructions": [const, call, ret]}]},
    {"name": "anchor", "params": [], "metadata": {},
     "blocks": [{"id": 0, "instructions": [const, ret]}]}]}
cases = [("success", json.dumps(body), 0, 1, "typed", None),
         ("malformed-json", "{", -1, 0, "typed", "static-v2/json"),
         ("schema", '{"schema_version":42}', -1, 1, "typed", "static-v2/function-index")]
# V2 frame binding precedes core schema; the earlier dual-invalid input stays.
schema_only = copy.deepcopy(body)
schema_only["schema_version"] = 42
cases.append(("schema-with-bound-frame", json.dumps(schema_only), -1, 1, "typed", "invalid schema_version"))
invalid = copy.deepcopy(body)
invalid["functions"][0]["blocks"][0]["instructions"].insert(2, {
    "op": "newbox", "dst": 2, "type": "Unsupported", "args": []})
cases.append(("generic-abort", json.dumps(invalid), -1, 1, "typed", "unsupported_newbox_type"))
invalid = copy.deepcopy(body)
invalid["functions"][0]["metadata"]["exact_seed_backend_route"] = dict(
    tag="substring_concat_loop_ascii", source_route="string_kernel_plans.loop_payload",
    proof="string_kernel_plan_concat_triplet_loop_payload", selected_value=1)
cases.append(("exact-seed-reject", json.dumps(invalid), -1, 1, "typed", "exact-seed route forbidden"))
invalid = copy.deepcopy(body)
invalid["functions"][1]["metadata"]["dynamic_v2_aot_call_admission_v2"] = {}
cases.append(("dynamic-reject", json.dumps(invalid), -1, 1, "typed", "selected Dynamic entry requires"))
# Empty call rows still select the typed consumer. No Map capability is claimed.
empty = {"functions": [copy.deepcopy(body["functions"][1])]}
empty["functions"][0]["name"] = "main"
cases.extend([
    ("empty-v2-success", json.dumps(empty), 0, 1, "selected-empty-v2", None),
    ("empty-v2-json", "{", -1, 0, "selected-empty-v2", "json read error:"),
    ("empty-v2-schema", '{"schema_version":42}', -1, 1, "selected-empty-v2", "invalid schema_version"),
])
for label, metadata, instructions, error in (
    ("global", {}, [const, {"op": "mir_call", "mir_call": {
        "callee": {"type": "Global", "name": "print"}, "args": [1]}}, ret], None),
    ("extern", {}, [const, {"op": "mir_call", "mir_call": {
        "callee": {"type": "Extern", "name": "nyash.console.log"}, "args": [1]}}, ret],
     "published_extern_not_allowed"),
    ("seed", {"exact_seed_backend_route": dict(
        tag="substring_concat_loop_ascii", source_route="string_kernel_plans.loop_payload",
        proof="string_kernel_plan_concat_triplet_loop_payload", selected_value=1)}, [const, ret], "exact-seed route forbidden"),
):
    value = copy.deepcopy(empty)
    value["functions"][0]["metadata"] = metadata
    value["functions"][0]["blocks"][0]["instructions"] = instructions
    cases.append(("empty-v2-" + label, json.dumps(value), -1, 1, "selected-empty-v2", error))
if len(sys.argv) > 2:
    cases.append(("source-dynamic", Path(sys.argv[2]).read_text(), 0, 1, "generic", None))
# A copied constant can carry i1 metadata without an emitted SSA definition.
# Both branch outcomes must compile; the generic emitter must inline the value.
for bit in (0, 1):
    branch = {"functions": [{"name": "main", "params": [],
        "metadata": {"value_types": {"1": "i1", "2": "i1"}}, "blocks": [
            {"id": 0, "instructions": [dict(const, dst=1, value={"type": "i1", "value": bool(bit)}),
                {"op": "copy", "dst": 2, "src": 1},
                {"op": "branch", "cond": 2, "then": 1, "else": 2}]},
            {"id": 1, "instructions": [dict(const, dst=3), dict(ret, value=3)]},
            {"id": 2, "instructions": [dict(const, dst=4, value={"type": "i64", "value": 0}), dict(ret, value=4)]}]}]}
    cases.append((f"copied-bool-branch-{bit}", json.dumps(branch), 0, 1, "generic", None))
    inverted = copy.deepcopy(branch)
    instructions = inverted["functions"][0]["blocks"][0]["instructions"]
    instructions.insert(2, {"op": "unop", "operation": "not", "src": 2, "dst": 5})
    instructions[3]["cond"] = 5
    cases.append((f"legacy-not-{bit}", json.dumps(inverted), 0, 1, "generic", None))
    if bit:
        for name, value in (
            ("null", {"type": "null", "value": None}),
            ("real", {"type": "i64", "value": 1.5}),
            ("missing", {"type": "i64"}),
        ):
            instructions[0]["value"] = value
            cases.append((f"unreadable-not-{name}", json.dumps(inverted), -1, 1, "generic",
                          "first_op=unop owner_hint=unknown reason=unsupported_constant_payload"))
        instructions[0]["value"] = {"type": "null", "value": None}
        earlier_refusal = copy.deepcopy(inverted)
        earlier_refusal["functions"][0]["blocks"][0]["instructions"].insert(
            0, {"op": "fault_frame_enter", "dst": 6, "mode": "root_owned"})
        cases.append(("unreadable-after-earlier-refusal", json.dumps(earlier_refusal), -1, 1,
                      "generic", "first_op=fault_frame_enter owner_hint=unknown reason=unknown_op"))
        dead = copy.deepcopy(empty)
        dead["functions"][0]["blocks"][0]["instructions"] = [
            dict(const, dst=6, value={"type": "null", "value": None}),
            {"op": "copy", "dst": 7, "src": 6}, const, ret,
        ]
        cases.append(("dead-unreadable-copy", json.dumps(dead), 0, 1, "generic", None))
        used = copy.deepcopy(dead)
        used["functions"][0]["blocks"][0]["instructions"][-1] = dict(ret, value=7)
        cases.append(("unreadable-ret-source", json.dumps(used), -1, 1,
                      "generic", "reason=unsupported_constant_payload"))
# Deferred storage failure: earlier schema validation wins, actual demand fails.
oom_cases = []
for fail_at, count in ((1, 1), (2, 17)):
    for label, base, expected, mode, error in (
        ("schema", body, -1, "typed", "invalid schema_version"),
        ("generic-demand", body, -1, "typed", "named_outcome_storage_failed"),
        ("same-module-demand", body, -1, "typed", "named_outcome_storage_failed"),
    ):
        value = copy.deepcopy(base)
        if label == "schema":
            value["schema_version"] = 42
        index = 0
        if label == "same-module-demand":
            # The anchor can be replaced by the existing constant-call pattern.
            # A separate registered definition reaches the actual same-module walker.
            value["functions"][0]["metadata"]["same_module_function_definitions"].append(
                {"target_symbol": "nested", "definition_kind": "same_module_function"})
            nested = copy.deepcopy(body["functions"][1])
            nested["name"] = "nested"
            value["functions"].append(nested)
            index = 2
        value["functions"][index]["blocks"][0]["instructions"][2:2] = [
            {"op": "newbox", "dst": 2 + i, "type": "MapBox", "args": []}
            for i in range(count)]
        # Place the same-module demand before its ret.
        if index:
            instructions = value["functions"][index]["blocks"][0]["instructions"]
            instructions.append(instructions.pop(1))
        oom_cases.append((f"oom-{fail_at}-{label}", json.dumps(value), expected, 1,
                          mode, error, fail_at))
# Document counters cover its leaks; ASan covers invalid access/double frees.
# LLVM/global allocations are outside this narrow document ownership assertion.
env = dict(os.environ, ASAN_OPTIONS="detect_leaks=0", HAKO_BACKEND_COMPILE_RECIPE="pure-first")
with tempfile.TemporaryDirectory(prefix="hakorune-document-test-") as directory:
    work = Path(directory)
    for label, text, rc, parsed, mode, error, fail_at in (
            [(*case, 0) for case in cases] + oom_cases):
        source, output = work / (label + ".json"), work / (label + ".o")
        source.write_text(text)
        result = subprocess.run([sys.argv[1], str(source), str(output), mode],
                                text=True, capture_output=True, env=dict(
                                    env, TEST_NAMED_REALLOC_FAIL_AT=str(fail_at)))
        assert result.returncode == 0, (label, result.stdout, result.stderr)
        assert result.stdout.strip() == f"rc={rc} reads=1 parsed={parsed} freed={parsed}", result
        if error:
            assert error in result.stderr, result
        assert output.exists() == (rc == 0), label
        if label.startswith(("copied-bool-branch-", "legacy-not-")) or label == "dead-unreadable-copy":
            entry = Path(__file__).with_name("static_v2_ny_main_entry.c")
            exe = output.with_suffix(".exe")
            run_link(["cc", str(output), str(entry), "-o", str(exe)], check=True, capture_output=False, text=False)
            truthy = label == "dead-unreadable-copy" or label.endswith("1") != label.startswith("legacy-not-")
            assert subprocess.run([str(exe)]).returncode == (30 if truthy else 0)
        print(label, result.stdout.strip())
