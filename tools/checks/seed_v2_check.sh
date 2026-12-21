#!/usr/bin/env bash
# Regression check of the saved v2 seeds: a check of the seed route, not the
# seed promotion condition (design/selfhost-bootstrap-route-ssot.md).
#
# For every row of tools/checks/manifests/seed_v2_manifest.toml, in order:
#   1. the saved bytes match the row's length and SHA-256, schema and
#      transport version (all rows are checked before anything runs);
#   2. the seed alone is copied to an empty directory, with no source and no
#      HAKO_ROOT/NYASH_ROOT, and built through the existing seed route
#      `--mir-json-file seed.json --emit-exe seed.exe --emit-exe-nyrt <runtime>`;
#   3. the EXE runs there, and its stdout, stderr and exit match `expect`;
#      a row expected to be refused must be refused by that exact name.
# The first difference stops the check.
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: tools/checks/seed_v2_check.sh [--bin PATH] [--runtime DIR]
  --bin PATH     hakorune binary (default: target/release/hakorune)
  --runtime DIR  directory with the runtime archive and the backend library
                 named in the manifest's [build] runtime_files
                 (default: target/release)
USAGE
}

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/target/release/hakorune"
RUNTIME="$ROOT/target/release"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --bin) BIN="${2:?--bin needs a path}"; shift 2 ;;
    --runtime) RUNTIME="${2:?--runtime needs a directory}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"
RUNTIME="$(cd "$RUNTIME" && pwd)"
[ -x "$BIN" ] || { echo "[seed-v2-check] FAIL no executable binary: $BIN" >&2; exit 1; }

T="$(mktemp -d)"
trap 'rm -rf "${T:?}"' EXIT

python3 - "$ROOT" "$BIN" "$RUNTIME" "$T" <<'PY'
import hashlib, json, os, re, shlex, shutil, subprocess, sys, tomllib

root, binary, runtime, work = sys.argv[1:5]
manifest = tomllib.load(open(os.path.join(root, "tools/checks/manifests/seed_v2_manifest.toml"), "rb"))
build, run = manifest["build"], manifest["run"]

def fail(message):
    print(f"[seed-v2-check] FAIL {message}", file=sys.stderr)
    sys.exit(1)

for name in build["runtime_files"]:
    if not os.path.isfile(os.path.join(runtime, name)):
        fail(f"runtime file missing: {os.path.join(runtime, name)}")

# The whole environment of the seed route and of its EXE.
env = {"PATH": "/usr/bin:/bin", **run["env"],
       "HAKO_AOT_FFI_LIB": os.path.join(runtime, "libhako_llvmc_ffi.so"),
       "NYASH_NY_LLVM_OPT_TOOL": build["llvm_opt_tool"],
       "NYASH_NY_LLVM_LLC_TOOL": build["llvm_llc_tool"]}

# 1. Every saved byte first: length, SHA-256, schema and transport version.
rows = manifest["seed"]
for row in rows:
    data = open(os.path.join(root, row["path"]), "rb").read()
    if len(data) != row["bytes"]:
        fail(f"{row['path']}: {len(data)} bytes, manifest says {row['bytes']}")
    digest = hashlib.sha256(data).hexdigest()
    if digest != row["sha256"]:
        fail(f"{row['path']}: sha256 {digest}, manifest says {row['sha256']}")
    document = json.loads(data)
    version = document.get("canonical_transport_v1", {}).get("version")
    if document.get("schema_version") != row["schema"] or version != row["transport_version"]:
        fail(f"{row['path']}: schema {document.get('schema_version')} / transport {version}, "
             f"manifest says {row['schema']} / {row['transport_version']}")

TAG = re.compile(r"\[freeze:contract\]\[[^\]]*\]")
expectations = {}
for index, row in enumerate(rows):
    expect_path = os.path.join(root, row["expect"])
    if expect_path not in expectations:
        expectations[expect_path] = json.load(open(expect_path))
    key = os.path.relpath(os.path.join(root, row["path"]), os.path.dirname(expect_path))
    expected = expectations[expect_path].get(key)
    if expected is None:
        fail(f"{row['path']}: no expectation `{key}` in {row['expect']}")

    # 2. The seed alone, in an empty directory.
    seat = os.path.join(work, str(index))
    os.mkdir(seat)
    shutil.copyfile(os.path.join(root, row["path"]), os.path.join(seat, "seed.json"))
    built = subprocess.run([binary, "--mir-json-file", "seed.json", "--emit-exe", "seed.exe",
                            "--emit-exe-nyrt", runtime], cwd=seat, env=env, capture_output=True)
    if "refusal" in expected:
        found = TAG.search(built.stderr.decode(errors="replace"))
        if built.returncode == 0 or not found or found.group(0) != expected["refusal"]:
            fail(f"{row['path']}: expected refusal {expected['refusal']}, got exit {built.returncode} "
                 f"{found.group(0) if found else built.stderr.decode(errors='replace').strip()[-200:]}")
        continue
    if built.returncode != 0 or not os.path.isfile(os.path.join(seat, "seed.exe")):
        fail(f"{row['path']}: seed route failed (exit {built.returncode}): "
             f"{built.stderr.decode(errors='replace').strip()[-300:]}")

    # 3. Its run, against the expectation.
    ran = subprocess.run([os.path.join(seat, "seed.exe")], cwd=seat, env=env, capture_output=True, timeout=60)
    actual = {"stdout": ran.stdout.decode(errors="replace"), "stderr": ran.stderr.decode(errors="replace"),
              "exit": ran.returncode}
    for field in ("exit", "stdout", "stderr"):
        if actual[field] != expected[field]:
            fail(f"{row['path']}: {field} {actual[field]!r}, expected {expected[field]!r}")

refused = sum("refusal" in expectations[os.path.join(root, row["expect"])][
    os.path.relpath(os.path.join(root, row["path"]), os.path.dirname(os.path.join(root, row["expect"])))]
    for row in rows)
print(f"[seed-v2-check] ok rows={len(rows)} ran={len(rows) - refused} refused={refused}")

# Fault regression: compare both links against the same fixed observations.
fault = manifest["fault_injection"]
fault_expected = json.load(open(os.path.join(root, fault["expect"])))
observer = os.path.join(work, "array_fault.o")
fault_env = {**env, "CC": "cc"}
compiled = subprocess.run(
    ["cc", "-std=gnu11", "-Wall", "-Wextra", "-Werror", "-I", os.path.join(root, "include"),
     "-c", os.path.join(root, fault["probe"]), "-o", observer],
    env=fault_env, capture_output=True, timeout=60)
if compiled.returncode:
    fail(f"Fault observer build (exit {compiled.returncode}): {compiled.stderr.decode(errors='replace')}")

wrap = ("nyash.array.checked_new_v1", "nyash.array.checked_empty_end_v1",
        "nyash.array.checked_text_end_v1", "free")
link_flags = shlex.join([observer, *(f"-Wl,--wrap={symbol}" for symbol in wrap)])
seeds = {row["path"]: row for row in rows}
fault_runs = 0
direct_sources = set()
for path in fault["seeds"]:
    row = seeds[path]
    # One direct link per source: a v3 seed shares its v2 twin's direct run.
    routes = ("seed",) if row["source"] in direct_sources else ("direct", "seed")
    direct_sources.add(row["source"])
    for route in routes:
        # The saved-byte route sees no source or checkout root in its build cwd.
        seat = os.path.join(work, f"fault-{fault_runs}")
        os.mkdir(seat)
        if route == "seed":
            shutil.copyfile(os.path.join(root, path), os.path.join(seat, "seed.json"))
            source_args, build_cwd = ["--mir-json-file", "seed.json"], seat
        else:
            source_args = ["--backend", "mir", "--verify", os.path.join(root, row["source"])]
            build_cwd = root
        exe = os.path.join(seat, "fault.exe")
        built = subprocess.run(
            [binary, *source_args, "--emit-exe", exe, "--emit-exe-nyrt", runtime,
             "--emit-exe-libs", link_flags],
            cwd=build_cwd, env=fault_env, capture_output=True, timeout=60)
        if built.returncode or not os.path.isfile(exe):
            fail(f"{path}: {route} Fault build (exit {built.returncode}): "
                 f"{built.stderr.decode(errors='replace').strip()[-500:]}")
        for mode in ("new-first", "old-end"):
            ran = subprocess.run([exe], cwd=seat, env={**env, "AB1_TEST_FAULT": mode},
                                 capture_output=True, timeout=60)
            actual = {"exit": ran.returncode, "stdout": ran.stdout.decode(errors="replace"),
                      "stderr": ran.stderr.decode(errors="replace")}
            for field in ("exit", "stdout", "stderr"):
                expected = fault_expected[mode][field]
                if actual[field] != expected:
                    fail(f"{path}: {route} {mode}: {field} {actual[field]!r}, expected {expected!r}")
            fault_runs += 1
            print(f"[seed-v2-check] fault ok {os.path.basename(path)} {route} {mode} "
                  f"{json.dumps(actual, ensure_ascii=False)}")
print(f"[seed-v2-check] fault ok runs={fault_runs}")
PY
