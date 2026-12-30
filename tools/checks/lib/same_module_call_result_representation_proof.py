#!/usr/bin/env python3
"""Check same-module Call results used as loop carriers in closed executables."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from typing import Any


APP_DIR = Path("apps/same-module-call-result-representation-proof")
ARTIFACT_DIR = Path("target/checks/same-module-call-result-representation-proof")
CASES = {
    "forward_direct": 6,
    "forward_copy": 6,
    "reverse_direct": 6,
    "typed_forward": 6,
    "valid_numeric_control": 6,
}


class ProofFailure(RuntimeError):
    pass


def run(
    argv: list[str], root: Path, env: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    merged = os.environ.copy()
    if env:
        merged.update(env)
    return subprocess.run(
        argv, cwd=root, env=merged, text=True, capture_output=True, check=False
    )


def require_success(completed: subprocess.CompletedProcess[str], label: str) -> None:
    if completed.returncode != 0:
        raise ProofFailure(
            f"{label} failed rc={completed.returncode}\n"
            f"stdout:\n{completed.stdout}\nstderr:\n{completed.stderr}"
        )


def build_bins(root: Path) -> dict[str, Path]:
    target = root / os.environ.get("CARGO_TARGET_DIR", "target")
    common = ["cargo", "build", "-q", "--features", "llvm-harness", "--bin", "hakorune"]
    require_success(run(common, root), "debug build")
    require_success(run([*common, "--release"], root), "release build")
    return {
        "debug": target / "debug/hakorune",
        "release": target / "release/hakorune",
    }


def verify_source(root: Path) -> dict[str, Any]:
    sources = {
        name: (root / APP_DIR / f"{name}.hako").read_text(encoding="utf-8")
        for name in CASES
    }
    combined = "\n".join(sources.values())
    if re.search(r"\bHMI\b|\bHmi", combined):
        raise ProofFailure("S0 fixture must remain HMI-independent")

    forward = sources["forward_direct"]
    if forward.index("static box OrderConsumerV1") > forward.index(
        "static box OrderProviderV1"
    ):
        raise ProofFailure("forward provider must remain after its consumer")
    reverse = sources["reverse_direct"]
    if reverse.index("static box OrderProviderV1") > reverse.index(
        "static box OrderConsumerV1"
    ):
        raise ProofFailure("reverse provider must remain before its consumer")
    for name in ("forward_direct", "forward_copy", "reverse_direct"):
        if re.search(r"\bseed\(\)\s*:\s*", sources[name]):
            raise ProofFailure(f"{name} provider must remain return-untyped")
    if len(re.findall(r"\bseed\(\)\s*:\s*i64", sources["typed_forward"])) != 1:
        raise ProofFailure("typed forward control must contain one exact i64 return annotation")
    if "local pos = initial" not in sources["forward_copy"]:
        raise ProofFailure("forward copy case must retain one explicit local carrier copy")
    if "ProviderV1" in sources["valid_numeric_control"]:
        raise ProofFailure("numeric control must not depend on a same-module provider")

    for path in (root / APP_DIR).glob("*.hako"):
        lines = len(path.read_text(encoding="utf-8").splitlines())
        if lines >= 800:
            raise ProofFailure(f"source must stay below 800 lines: {path} has {lines}")
    return {
        "forward_provider_after_consumer": True,
        "reverse_provider_before_consumer": True,
        "untyped_provider_cases": 3,
        "typed_forward_controls": 1,
        "hmi_source_mentions": 0,
    }


def run_case(
    root: Path, binary: Path, runtime: Path, mode: str, name: str
) -> dict[str, int]:
    fixture = root / APP_DIR / f"{name}.hako"
    log = root / ARTIFACT_DIR / f"{mode}.{name}.log"
    env = {
        "HAKO_ROOT": str(root),
        "NYASH_ROOT": str(root),
        "NYASH_DISABLE_PLUGINS": "1",
        "HAKO_NYRT_PLUGIN_HOST": "off",
        "NYASH_LLVM_SKIP_BUILD": "1",
        "HAKO_AOT_FFI_LIB": os.environ.get("HAKO_AOT_FFI_LIB", str(runtime / "libhako_llvmc_ffi.so")),
        "NYASH_NY_LLVM_COMPILER": os.environ.get("NYASH_NY_LLVM_COMPILER", str(runtime / "ny-llvmc")),
    }
    with tempfile.TemporaryDirectory(prefix="same-module-call-") as work:
        program = Path(work) / "program"
        env["TMPDIR"] = work
        built = run([str(binary), "--emit-exe", str(program), "--emit-exe-nyrt",
                     str(runtime), str(fixture)], root, env)
        log.write_text(built.stdout + built.stderr, encoding="utf-8")
        require_success(built, f"{mode} {name} EXE build")
        if not program.is_file():
            raise ProofFailure(f"{mode} {name} build did not produce an executable")
        completed = run([str(program)], root, env)
        with log.open("a", encoding="utf-8") as evidence:
            evidence.write(completed.stdout + completed.stderr)

    expected = CASES[name]
    if completed.returncode != expected or completed.stderr:
        raise ProofFailure(
            f"{mode} {name} expected exit {expected} and empty stderr, "
            f"got exit {completed.returncode} and stderr {completed.stderr!r}"
        )
    return {"returncode": completed.returncode}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs="?", default=".")
    parser.add_argument("--bin", type=Path, help="test an already built LLVM harness CLI")
    parser.add_argument("--runtime", type=Path, help="use an already built native runtime directory")
    args = parser.parse_args()
    root = Path(args.root).resolve()
    runtime = (args.runtime or root / "target/quick").resolve()
    (root / ARTIFACT_DIR).mkdir(parents=True, exist_ok=True)

    source = verify_source(root)
    bins = {"provided": args.bin.resolve()} if args.bin else build_bins(root)
    modes = {
        mode: {name: run_case(root, binary, runtime, mode, name) for name in CASES}
        for mode, binary in bins.items()
    }
    if len(modes) == 2 and modes["debug"] != modes["release"]:
        raise ProofFailure("debug/release normalized observation drift")

    observation = {
        "schema_version": 2,
        "row": "R0-SAME-MODULE-CALL-RESULT-REP0-S0",
        "source": source,
        "modes": modes,
    }
    (root / ARTIFACT_DIR / "s0_observation.json").write_text(
        json.dumps(observation, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    for mode, results in modes.items():
        for name, result in results.items():
            print(f"{mode} {name} exit={result['returncode']}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ProofFailure as exc:
        print(f"[same-module-call-result-representation-proof] ERROR: {exc}", file=sys.stderr)
        raise SystemExit(1)
