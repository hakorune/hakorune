#!/usr/bin/env python3
"""Pass the unchanged A JSON to the production C reader; derive verifier-only cases.

Keep the optional output directory to observe counts with the sibling .gdb script.
Use RC_WIRE_OBSERVATION=issued, one-share, nullable, or overflow with the
corresponding EXE (issued-observed for issued and overflow).
"""
import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile

from published_lifecycle_v4_test_support import ARCHIVE, TESTS, checked, compile_driver, env, run


def set_terminator(block, instruction, *targets):
    block["terminator"] = {"index": len(block["instructions"]), "instruction": instruction}
    block["edges"] = [{"target": target, "args": None} for target in targets]


def add_row(block, instruction):
    block["instructions"].append({"index": len(block["instructions"]), "instruction": instruction})
    block["terminator"]["index"] += 1


def jump(block, target):
    set_terminator(block, {"op": "jump", "target": target, "args": None}, target)


def invoke(block, frame, operation, normal, fault):
    set_terminator(block, {
        "op": "invoke", "fault_frame": frame, "operation": operation, "normal": normal, "fault": fault,
    }, normal, fault)


def operation(block):
    return block["terminator"]["instruction"]["operation"]


def new_block(blocks, number):
    block = {"id": number, "instructions": []}
    blocks[number] = block
    return block


def graph(source):
    program = copy.deepcopy(source)
    function = next(row for row in program["functions"] if row["name"] == "Helpers.probe/0")
    return program, function, {row["id"]: row for row in function["blocks"]}


def derivative(source, case):
    program, function, blocks = graph(source)
    frame = blocks[17]["terminator"]["instruction"]["fault_frame"]
    release = operation(blocks[21])

    if case == "one-share":
        invoke(blocks[17], frame, operation(blocks[17]), 18, 22)
        for number in (26, 27, 28, 29):
            del blocks[number]
    elif case == "retain-to-copy":
        add_row(blocks[17], {"dst": 11, "op": "copy", "src": 7})
        jump(blocks[17], 26)
    elif case == "before-acquire":
        invoke(new_block(blocks, 37), frame, operation(blocks[17]), 26, 22)
        invoke(blocks[17], frame, dict(release, value=7, site=12), 37, 22)
    elif case == "double-release":
        invoke(blocks[21], frame, release, 37, 22)
        invoke(new_block(blocks, 37), frame, dict(release, site=12), 14, 22)
    elif case == "missing-release":
        jump(blocks[21], 14)
    elif case == "missing-mid-fault-cleanup":
        invoke(blocks[27], frame, dict(operation(blocks[22]), site=7), 28, 37)
        jump(blocks[28], 38)
        jump(new_block(blocks, 37), 38)
        set_terminator(new_block(blocks, 38), {"op": "return_fault", "fault_frame": frame})
    elif case == "normal-slot-on-fault":
        invoke(blocks[17], frame, operation(blocks[17]), 26, 37)
        invoke(new_block(blocks, 37), frame, dict(release, value=7, site=12), 38, 39)
        jump(new_block(blocks, 38), 22)
        jump(new_block(blocks, 39), 22)
    elif case == "duplicate-phi-transfer":
        add_row(blocks[21], dict(blocks[21]["instructions"][0]["instruction"], dst=11))
    else:
        raise ValueError(case)
    function["blocks"] = list(blocks.values())
    return program


def nullable(source):
    program = copy.deepcopy(source)
    program["functions"] = program["functions"][:1]
    root = program["functions"][0]
    blocks = {}
    entry = new_block(blocks, 0)
    entry["instructions"] = [
        {"index": index, "instruction": instruction}
        for index, instruction in enumerate([
            {"op": "fault_frame_enter", "dst": 0, "mode": "root_owned"},
            {"op": "const_null", "dst": 1},
            {"op": "copy", "src": 1, "dst": 2},
            {"op": "const_i64", "value": 30, "dst": 3},
        ])
    ]
    slot = {"object_id": 0, "value": 2, "nullable": True}
    invoke(entry, 0, dict(slot, kind="counted_box_retain", site=0), 1, 3)
    invoke(new_block(blocks, 1), 0, dict(slot, kind="counted_box_release", site=1,
                                        end=[{"kind": "release_outer"}]), 2, 3)
    set_terminator(new_block(blocks, 2), {"op": "return", "value": 3})
    set_terminator(new_block(blocks, 3), {"op": "return_fault", "fault_frame": 0})
    root["blocks"] = list(blocks.values())
    return program


def verify(work, original):
    source = json.loads(original.read_bytes())
    print("A SHA-256", hashlib.sha256(original.read_bytes()).hexdigest())
    driver = compile_driver(work)

    def compile_input(name, path, observe=False):
        obj = work / (name + ".o")
        settings = env(NYASH_PERF_COUNTERS="1" if observe else "0")
        result = run([driver, path, obj], env=settings)
        assert not list(work.glob(obj.name + ".*")), (name, result)
        return obj, result

    def save(name, data):
        path = work / (name + ".json")
        path.write_text(json.dumps(data))
        return path

    def execute(name, path, observed):
        obj, compiled = compile_input(name, path, observed)
        assert compiled.returncode == 0 and obj.is_file(), (name, compiled)
        exe = work / name
        probe = []
        if observed:
            probe = ["-g", TESTS / "published_lifecycle_v4_counted_probe.c",
                     *("-Wl,--wrap=" + symbol for symbol in [
                         "malloc", "free", "nyash.observe.object_storage_event_v1",
                         "nyash.fault.frame_init_v1", "nyash.fault.report_final_v1",
                     ])]
        checked(["cc", obj, *probe, ARCHIVE, "-lpthread", "-ldl", "-lm", "-o", exe])
        result = run([exe], env=env())
        expected = ""
        if observed:
            events = 0 if name == "nullable" else 1
            expected = f"OBJECT alloc={events} end={events} free={events} reclaim=0 fault=0\n"
        assert (result.returncode, result.stdout, result.stderr) == (30, expected, ""), (name, result)
        print(name, result.returncode, repr(result.stdout), repr(result.stderr))

    execute("issued", original, False)
    execute("issued-observed", original, True)
    execute("one-share", save("one-share", derivative(source, "one-share")), True)
    execute("nullable", save("nullable", nullable(source)), True)

    for case, phase in {
        "retain-to-copy": "counted-invalid-slot",
        "before-acquire": "counted-invalid-slot",
        "double-release": "counted-invalid-slot",
        "missing-release": "counted-live-at-return",
        "missing-mid-fault-cleanup": "counted-live-at-return",
        "normal-slot-on-fault": "counted-invalid-slot",
        "duplicate-phi-transfer": "counted-duplicate-phi-consume",
    }.items():
        obj, result = compile_input(case, save(case, derivative(source, case)))
        assert result.returncode == 1 and not obj.exists(), (case, result)
        assert "[published-lifecycle-v4/unsupported-cohort]" in result.stderr, (case, result)
        assert f"phase={phase} " in result.stderr, (case, result)
        print(case, result.returncode, result.stderr.rstrip())


if __name__ == "__main__":
    assert 2 <= len(sys.argv) <= 3, "pass the untouched A JSON and optionally an empty output directory"
    original_path = Path(sys.argv[1])
    if len(sys.argv) == 3:
        verify(Path(sys.argv[2]), original_path)
    else:
        with tempfile.TemporaryDirectory(prefix="hako-v4-counted-") as directory:
            verify(Path(directory), original_path)
