"""Check explicit source-level cleanup orders against completed physical MIR."""
import argparse
import json
import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

END = {
    "string_end": ("text", "value"),
    "string_end_if_owned": ("text", "value"),
    "counted_box_release": ("array", "value"),
    "dynamic_carrier_end": ("dynamic", "carrier"),
}


class Mir:
    def __init__(self, path, name="main"):
        program = json.loads(path.read_text())
        function, = (f for f in program["functions"] if f["name"] == name)
        self.terms = {b["id"]: b["terminator"]["instruction"] for b in function["blocks"]}
        self.rows = {b["id"]: [r["instruction"] for r in b["instructions"]] for b in function["blocks"]}
        self.instructions = [instruction for rows in self.rows.values() for instruction in rows]
        self.definitions = {row["dst"]: row for row in self.instructions if "dst" in row}

    def origins(self, value):
        pending, seen, origins = [value], set(), set()
        while pending:
            current = pending.pop()
            if current in seen:
                continue
            seen.add(current)
            row = self.definitions[current]
            if row["op"] == "phi":
                pending.extend(i["value"] for i in row["inputs"])
            elif row["op"] == "copy":
                pending.append(row["src"])
            else:
                origins.add(current)
        return origins

    def phi(self, block, origins):
        phi, = (i for i in self.rows[block] if i["op"] == "phi" and self.origins(i["dst"]) == origins)
        return phi

    def invoke(self, kind, **fields):
        match, = (
            (b, t) for b, t in self.terms.items()
            if t["op"] == "invoke" and t["operation"]["kind"] == kind
            and all(t["operation"].get(k) == v for k, v in fields.items())
        )
        return match

    def result(self, invocation):
        block, _ = invocation
        value, = (i["dst"] for i in self.instructions
                  if i["op"] == "invoke_normal_result" and i["invoke_block"] == block)
        return value

    def text(self, literal):
        return self.result(self.invoke("string_add", left={"kind": "static_text", "utf8": literal}))

    def trace(self, block, stop=None, guards=None):
        order = []
        seen = set()
        steps = []
        while block != stop:
            assert block not in seen, f"cycle before expected continuation: {block}"
            seen.add(block)
            term = self.terms[block]
            if term["op"] == "jump":
                block = term["target"]
                continue
            if term["op"] == "branch" and guards is not None and term["condition"] in guards:
                block = term["then"] if guards[term["condition"]] else term["else"]
                continue
            if term["op"] != "invoke" or term["operation"]["kind"] not in END:
                return order, term["op"], steps
            operation = term["operation"]
            kind, field = END[operation["kind"]]
            if kind == "array":
                assert operation["builtin_target"] == "array", operation
            order.append((kind, operation[field]))
            steps.append(term)
            block = term["normal"]
        return order, "continue", steps

    def expect(self, block, order, finish, stop=None, guards=None):
        actual, terminal, steps = self.trace(block, stop, guards)
        assert (actual, terminal) == (order, finish), f"expected {order, finish}, observed {actual, terminal}"
        return steps


def op(kind, value):
    return {"kind": kind, "value": value}


def array_static_owned(path):
    mir = Mir(path)
    a, t = mir.result(mir.invoke("array_new")), mir.text("p")
    (s,) = (x["operation"]["value"]["value"] for x in mir.terms.values()
            if x.get("operation", {}).get("kind") == "string_print"
            and x["operation"]["value"]["kind"] == "text_operand")
    _, output = mir.invoke("string_print", value=op("text_operand", s))
    mir.expect(output["normal"], [("text", s), ("text", t), ("array", a)], "return")
    mir.expect(output["fault"], [("text", s), ("text", t), ("array", a)], "return_fault")


def owned_static_array(path):
    mir = Mir(path)
    t, a = mir.text("p"), mir.result(mir.invoke("array_new"))
    (s,) = (x["operation"]["value"]["value"] for x in mir.terms.values()
            if x.get("operation", {}).get("kind") == "string_print"
            and x["operation"]["value"]["kind"] == "text_operand")
    _, output = mir.invoke("string_print", value=op("text_operand", s))
    mir.expect(output["normal"], [("text", s), ("array", a), ("text", t)], "return")
    mir.expect(output["fault"], [("text", s), ("array", a), ("text", t)], "return_fault")


def inner_text(path):
    mir = Mir(path, "Main.r/1")
    t, u = mir.text("p"), mir.text("m")
    rebind = mir.invoke("string_add", right={"kind": "static_text", "utf8": "a"})
    current = mir.result(rebind)
    header = rebind[1]["operation"]["left"]["value"]
    header_block, = (
        b for b, term in mir.terms.items()
        if term.get("op") == "branch"
        and term["then"] == rebind[0]
    )
    assert any(i["op"] == "phi" and i["dst"] == header for i in mir.instructions)
    _, output = mir.invoke("string_print", value=op("owned_string", u))
    mir.expect(output["normal"], [("text", u)], "continue", stop=header_block)
    mir.expect(output["fault"], [("text", u), ("text", current), ("text", t)], "return_fault")


def rebind_fault(path):
    mir = Mir(path)
    old, younger = mir.text("o"), mir.text("y")
    a = mir.result(mir.invoke("array_new"))
    text_tmp = mir.result(mir.invoke("string_add", left=op("owned_string", old)))
    dynamic_tmp = mir.result(mir.invoke("dynamic_array_get", array=a))
    bind = mir.invoke("string_add", left=op("owned_string", text_tmp), right=op("dynamic_carrier", dynamic_tmp))
    new = mir.result(bind)
    print_current, _ = mir.invoke("string_print", value=op("owned_string", new))
    steps = mir.expect(bind[1]["normal"], [
        ("dynamic", dynamic_tmp), ("text", text_tmp), ("text", old),
    ], "continue", stop=print_current)
    first, _, replace = steps
    mir.expect(first["fault"], [
        ("text", text_tmp), ("text", new), ("array", a), ("text", younger), ("text", old),
    ], "return_fault")
    mir.expect(replace["fault"], [("text", new), ("array", a), ("text", younger)], "return_fault")
    _, final_print = mir.invoke("string_print", value=op("owned_string", younger))
    mir.expect(final_print["normal"], [("array", a), ("text", younger), ("text", new)], "return")


def dynamic_array(path):
    mir = Mir(path)
    a = mir.result(mir.invoke("array_new"))
    entry = mir.result(mir.invoke("ordinary_call"))
    output_block, output = mir.invoke("string_print", value={"kind": "static_text", "utf8": "exit"})
    (before,) = (term for term in mir.terms.values()
                 if term.get("operation", {}).get("kind") == "string_print"
                 and term["operation"]["value"]["kind"] == "dynamic_carrier")
    printed = before["operation"]["value"]["value"]
    fetch, = ((block, term) for block, term in mir.terms.items()
              if term.get("operation", {}).get("kind") == "dynamic_array_get"
              and mir.result((block, term)) != printed)
    rebound = mir.result(fetch)
    current = mir.phi(output_block, {entry, rebound})["dst"]
    guard, = (i["dst"] for i in mir.rows[output_block] if i["op"] == "phi"
              and all(mir.definitions[value]["op"] == "const_bool" for value in mir.origins(i["dst"])))
    mir.expect(output["normal"], [("array", a), ("dynamic", current)], "return", guards={guard: True})
    mir.expect(output["fault"], [("array", a), ("dynamic", current)], "return_fault", guards={guard: True})
    branch = mir.terms[fetch[1]["normal"]]
    header, = (i["dst"] for i in mir.instructions if i["op"] == "phi"
               and mir.origins(i["dst"]) == {entry, rebound} and i["dst"] != current)
    mir.expect(fetch[1]["normal"], [("dynamic", header)], "continue", stop=branch["else"],
               guards={branch["condition"]: True})


def borrowed_dynamic_text(path):
    mir = Mir(path)
    a, t = mir.result(mir.invoke("array_new")), mir.text("x")
    base = mir.result(mir.invoke("ordinary_call"))
    fetch = mir.invoke("dynamic_array_get", array=a)
    rebound = mir.result(fetch)
    output_block, output = mir.invoke("string_print", value=op("owned_string", t))
    current = mir.phi(output_block, {base, rebound})
    guard, = (i for i in mir.rows[output_block] if i["op"] == "phi"
              and all(mir.definitions[value]["op"] == "const_bool" for value in mir.origins(i["dst"])))
    def check_incoming(value_phi, flag_phi):
        values = {row["block"]: mir.origins(row["value"]) for row in value_phi["inputs"]}
        flags = {row["block"]: {mir.definitions[value]["value"] for value in mir.origins(row["value"])}
                 for row in flag_phi["inputs"]}
        assert flags == {pred: {origin == rebound for origin in origins}
                         for pred, origins in values.items()}
        assert all(origins <= {base, rebound} for origins in values.values())

    check_incoming(current, guard)
    header, = (row for row in mir.instructions if row["op"] == "phi"
               and row["dst"] != current["dst"] and mir.origins(row["dst"]) == {base, rebound})
    header_flag, = (row for row in mir.instructions if row["op"] == "phi"
                    and row["dst"] != guard["dst"] and mir.origins(row["dst"]) == mir.origins(guard["dst"]))
    check_incoming(header, header_flag)
    mir.expect(output["normal"], [("text", t), ("dynamic", current["dst"]), ("dynamic", base), ("array", a)],
               "return", guards={guard["dst"]: True})
    mir.expect(output["fault"], [("text", t), ("dynamic", current["dst"]), ("dynamic", base), ("array", a)],
               "return_fault", guards={guard["dst"]: True})
    mir.expect(output["normal"], [("text", t), ("dynamic", base), ("array", a)],
               "return", guards={guard["dst"]: False})
    mir.expect(output["fault"], [("text", t), ("dynamic", base), ("array", a)],
               "return_fault", guards={guard["dst"]: False})


CHECKS = {
    "array-static-owned": array_static_owned,
    "owned-static-array": owned_static_array,
    "inner-text": inner_text,
    "rebind-fault": rebind_fault,
    "dynamic-array": dynamic_array,
    "borrowed-dynamic-text": borrowed_dynamic_text,
}

SOURCES = {
    'array-static-owned': """
static box Main {
  main() {
    local a = [1, 2]
    local s = ""
    local t = "p" + "q"
    local i = 0
    loop(i < 3) {
      s = s + "a"
      print(a[i])
      i = i + 1
    }
    print(t)
    print(s)
    return 0
  }
}
""",
    'owned-static-array': """
static box Main {
  main() {
    local t = "p" + "q"
    local s = ""
    local a = [1, 2]
    local i = 0
    loop(i < 3) {
      s = s + "a"
      print(a[i])
      i = i + 1
    }
    print(t)
    print(s)
    return 0
  }
}
""",
    'dynamic-array': """
static box Main {
  id(a) { return a }
  main() {
    local d = Main.id(1)
    local a = [10, 20]
    local i = 0
    loop(i < 2) {
      print(a[i])
      d = a[i]
      i = i + 1
    }
    print("exit")
    return 0
  }
}
""",
    'borrowed-dynamic-text': """
static box Main {
  id(x) { return x }
  main() {
    local n = 2
    local a = [10, 20]
    local base = Main.id(5)
    local cur = base
    local t = "x" + "y"
    local i = 0
    loop(i < n) {
      if i == 1 {
        break
      }
      cur = a[i]
      print(i + 1)
      i = i + 1
    }
    print(t)
    return 0
  }
}
""",
    'inner-text': """
static box Main {
 r(n: i64): String {
  local s = ""
  local t = "p" + 1
  local i = 0
  loop(i < n) {
   s = s + "a"
   local u = "m" + 1
   print(u)
   i = i + 1
  }
   return s
 }
 main() {
  print(Main.r(2))
  return 0
 }
}
""",
    'rebind-fault': """
static box Main {
    main() {
        local s = "o" + "1"
        local younger = "y" + "2"
        local a = ["m", "n"]
        s = (s + "k") + a[0]
        print(s)
        print(younger)
        return 0
    }
}
""",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--runtime", type=Path, required=True)
    args = parser.parse_args()
    cli, runtime = args.bin.resolve(), args.runtime.resolve()
    env = dict(
        os.environ,
        NYASH_DISABLE_PLUGINS="1",
        NYASH_LLVM_SKIP_BUILD="1",
        HAKO_AOT_FFI_LIB=str(runtime / "libhako_llvmc_ffi.so"),
        NYASH_NY_LLVM_COMPILER=str(runtime / "ny-llvmc"),
        HAKO_BACKEND_COMPILE_RECIPE="pure-first",
        HAKO_BACKEND_COMPAT_REPLAY="none",
    )
    with TemporaryDirectory(prefix="loop-home-cleanup-order-") as directory:
        for name, check in CHECKS.items():
            source = Path(directory, name + ".hako")
            mir = Path(directory, name + ".json")
            source.write_text(SOURCES[name], encoding="utf-8")
            subprocess.run(
                [cli, "--dump-physical-program", mir, "--emit-exe-nyrt", runtime, source],
                env=env,
                check=True,
                timeout=60,
            )
            check(mir)
            print(f"{name} OK", flush=True)


if __name__ == "__main__":
    main()
