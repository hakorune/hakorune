#!/usr/bin/env python3
"""Check the generated Fault ABI and reject copied values at its consumers."""

import argparse
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "spec/runtime/fault_abi_v1.toml"
SHIMS = ROOT / "lang/c-abi/shims"
COMMENTS = re.compile(r'"(?:\\.|[^"\\])*"|/\*.*?\*/|//[^\n]*', re.S)
def abi_values() -> dict:
    with MANIFEST.open("rb") as source:
        return tomllib.load(source)


def c_literal_patterns() -> list[tuple[str, str]]:
    abi = abi_values()
    exit_value = abi["process"]["FAULT_EXIT"]
    tags = "|".join(map(str, abi["dynamic_tags"].values()))
    kinds = "|".join(map(str, abi["string_operands"].values()))
    return [
        ("Fault reason", r'nyash\.fault\.record_static_v1\\?"?\(\s*ptr\s+[^,]+,\s*i32\s+\d+\b'),
        ("process Fault exit",
         rf"\b(?:ret i(?:32|64) |select i1 [^\n]+, i64 |(?:_?exit|ExitProcess)\s*\(\s*){exit_value}\b"),
        ("String operand kind", rf"\binsertvalue %%nyrt\.string\.operand [^,]+, i32 (?:{kinds}), 0\b"
         rf"|\bstore %%nyrt\.string\.operand \{{ i32 (?:{kinds}),"),
        ("Dynamic tag", rf"\b(?:raw_tag|dynamic_tag|tag)\s*(?:==|!=|>=?|<=?)\s*(?:{tags})\b"
         rf"|\bicmp eq i32 %%k%[uzd], (?:{tags})\b"),
    ]


RUST_NUMBER = re.compile(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+(\w+)\s*:\s*\w+\s*=\s*(\d+)\b")
C_NUMBER = re.compile(r"(?m)^\s*#\s*define\s+(\w+)\s+\(?\s*(\d+)(?:[uUlL]*)\b")
OWNED_NAME = re.compile(r"FAULT_REASON|DYNAMIC_TAG|ARRAY_OWNED_PROFILE|(?:PROCESS|FAULT)_.*EXIT|EXIT_.*(?:PROCESS|FAULT)", re.I)


def without_comments(text: str) -> str:
    return COMMENTS.sub(lambda m: m[0] if m[0].startswith('"') else "\n" * m[0].count("\n"), text)


def c_emitter() -> list[str]:
    findings = []
    patterns = c_literal_patterns()
    paths = sorted(path for path in (SHIMS / "published_mir").rglob("*")
                   if path.is_file() and path.suffix in {".inc", ".c"})
    paths.append(SHIMS / "hako_llvmc_ffi_route.inc")
    for path in paths:
        text = without_comments(path.read_text())
        for meaning, pattern in patterns:
            for found in re.finditer(pattern, text):
                # Birth uses a separate bounded scalar ABI (kinds 1/2).
                if meaning == "Dynamic tag" and path.name.endswith("_v4_emit.inc") and re.search(
                    r"%%arg_(?:i64|int|bool)%u = $", text[:found.start()].rsplit("\n", 1)[-1]
                ):
                    continue
                line = text.count("\n", 0, found.start()) + 1
                findings.append(f"{path.relative_to(ROOT)}:{line}: literal {meaning}: {found[0]}")
    return findings


def owners() -> list[str]:
    findings = []
    for path in (ROOT / "spec").rglob("*.toml"):
        if path == MANIFEST:
            continue
        with path.open("rb") as source:
            overlap = tomllib.load(source).keys() & {"fault_reasons", "dynamic_tags", "array_owned_profiles"}
        if overlap:
            findings.append(f"{path.relative_to(ROOT)}: second ABI value table: {sorted(overlap)}")
    reason_values = set(abi_values()["fault_reasons"].values())
    projected_paths = {ROOT / "include/nyrt_fault_abi_values_v1.h", ROOT / "crates/hakorune_runtime/src/abi/fault_abi_v1.rs"}
    trees = [ROOT / "src", ROOT / "include", ROOT / "lang/c-abi/shims"]
    trees += sorted(p / "src" for p in (ROOT / "crates").iterdir() if (p / "src").is_dir())
    for tree in trees:
        for path in tree.rglob("*"):
            pattern = RUST_NUMBER if path.suffix == ".rs" else C_NUMBER
            if path.suffix not in {".rs", ".inc", ".h", ".c"} or path in projected_paths or not path.is_file():
                continue
            text = without_comments(path.read_text(errors="replace"))
            for m in pattern.finditer(text):
                is_kernel_reason = (path.name.startswith("fault_checked_") and
                                    int(m[2]) in reason_values and "_tests" not in path.stem)
                if OWNED_NAME.search(m[1]) or is_kernel_reason:
                    findings.append(f"{path.relative_to(ROOT)}:{text.count(chr(10), 0, m.start())+1}: copied ABI definition {m[1]}")
    return findings


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("guard", choices=("c-emitter", "owners"))
    args = parser.parse_args()
    if args.guard == "c-emitter":
        findings = c_emitter()
    else:
        findings = owners()
        if not findings:
            subprocess.run([sys.executable, "tools/fault_abi_codegen.py", "--check"], cwd=ROOT, check=True)
            result = subprocess.run(
                ["cargo", "run", "--quiet", "--manifest-path",
                 "tools/checks/rust_source_topology/Cargo.toml", "--bin", "mir_owner_census",
                 "--", str(ROOT), "--wire-symbols"], cwd=ROOT, check=False)
            if result.returncode:
                return result.returncode
    for item in findings:
        print(f"[fault-abi-{args.guard}] {item}", file=sys.stderr)
    if not findings:
        print(f"[fault-abi-{args.guard}] ok")
    return int(bool(findings))


if __name__ == "__main__":
    raise SystemExit(main())
