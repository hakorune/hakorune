#!/usr/bin/env python3
"""Exercise the independent C verifier with an issued replace-key program."""
import copy
import json
from pathlib import Path
import sys
import tempfile

from published_lifecycle_v4_counted_test import add_row, jump, operation, set_terminator
from published_lifecycle_v4_test_support import checked, compile_driver, env, run


def term(block):
    return block["terminator"]["instruction"]


def operations(blocks, kind):
    return [block for block in blocks.values() if term(block).get("operation", {}).get("kind") == kind]


def twice(blocks):
    first, replacement = operations(blocks, "map_install_residence")
    operation(replacement)["value"] = operation(first)["value"]


def without_retain(blocks):
    first, _ = operations(blocks, "map_install_residence")
    copied = operation(first)["value"]
    copy_block = next(block for block in blocks.values()
                      if any(row["instruction"].get("dst") == copied for row in block["instructions"]))
    assert operation(copy_block)["kind"] == "counted_box_retain"
    jump(copy_block, term(copy_block)["normal"])


def release_on_retain_fault(blocks):
    first, _ = operations(blocks, "map_install_residence")
    candidate = operation(first)["value"]
    retain = next(term(block) for block in operations(blocks, "counted_box_retain")
                  if operation(block)["value"] == candidate)
    cleanup = blocks[retain["fault"]]
    while term(cleanup)["op"] == "jump":
        cleanup = blocks[term(cleanup)["target"]]
    assert operation(cleanup)["kind"] == "map_end"
    term(cleanup)["operation"] = {
        "kind": "counted_box_release", "builtin_target": "map", "nullable": False, "end": [],
        "site": operation(cleanup)["site"], "value": retain["operation"]["value"],
    }


def missing_outcome_end(blocks):
    _, replacement = operations(blocks, "map_install_residence")
    detached = blocks[term(replacement)["normal"]]
    assert operation(detached)["kind"] == "map_end_outcome"
    jump(detached, term(detached)["normal"])


def borrow_across_replacement(blocks):
    first_get, next_get = operations(blocks, "map_borrow_residence")
    first_install, _ = operations(blocks, "map_install_residence")
    owner = operation(first_install)["value"]
    lender = next(row["instruction"]["src"] for block in blocks.values()
                  for row in block["instructions"] if row["instruction"].get("dst") == owner)
    borrowed = blocks[term(first_get)["normal"]]
    later = blocks[term(next_get)["normal"]]
    projection, original_copy = (row["instruction"] for row in borrowed["instructions"])
    assert original_copy["op"] == "copy"
    # Retain the live original local independently so only the raw loan, not
    # its originally retained SSA share, travels across replacement.
    original_copy["src"] = lender
    later["instructions"][1]["instruction"]["src"] = projection["dst"]


def keep_expired_borrow(blocks):
    first_get, _ = operations(blocks, "map_borrow_residence")
    _, replacement = operations(blocks, "map_install_residence")
    borrowed = blocks[term(first_get)["normal"]]["instructions"][0]["instruction"]["dst"]
    detached = blocks[term(replacement)["normal"]]
    add_row(blocks[term(detached)["normal"]], {"op": "keep_alive", "values": [borrowed]})


def borrow_on_fault(blocks):
    get, _ = operations(blocks, "map_borrow_residence")
    invocation = term(get)
    invocation["fault"] = invocation["normal"]
    set_terminator(get, invocation, invocation["normal"], invocation["fault"])


def verify(original, output):
    driver = compile_driver(output)
    checked([driver, original, output / "original.o", "--opt-level", "0"], env=env())
    program = json.loads(original.read_text())
    for mutate in (twice, without_retain, release_on_retain_fault, missing_outcome_end,
                   borrow_across_replacement, keep_expired_borrow, borrow_on_fault):
        changed = copy.deepcopy(program)
        function = next(fn for fn in changed["functions"] if fn["name"] == "main")
        blocks = {block["id"]: block for block in function["blocks"]}
        mutate(blocks)
        function["blocks"] = list(blocks.values())
        source, obj = (output / f"{mutate.__name__}.{suffix}" for suffix in ("json", "o"))
        source.write_text(json.dumps(changed, indent=2) + "\n")
        result = run([driver, source, obj, "--opt-level", "0"], env=env())
        assert result.returncode == 1 and not obj.exists(), (mutate.__name__, result)
        assert "[freeze:contract][published-lifecycle-" in result.stderr, (mutate.__name__, result)
        print(mutate.__name__, result.returncode, result.stderr.rstrip())


if __name__ == "__main__":
    assert 2 <= len(sys.argv) <= 3, "pass the replace-key physical JSON and optionally a new output directory"
    original = Path(sys.argv[1]).resolve()
    if len(sys.argv) == 3:
        output = Path(sys.argv[2]).resolve()
        output.mkdir()
        verify(original, output)
    else:
        with tempfile.TemporaryDirectory(prefix="hako-map-residence-") as directory:
            verify(original, Path(directory))
