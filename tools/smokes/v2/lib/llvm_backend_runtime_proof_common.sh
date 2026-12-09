#!/usr/bin/env bash
# Run an authored MIR fixture as a native executable.

llvm_backend_runtime_run_case() (
  local case_name="$1" input_mir="$2" expected_rc="$3"
  local compiler="${NYASH_NY_LLVM_COMPILER:-$NYASH_ROOT/target/release/ny-llvmc}"
  local runtime_dir="${NYASH_EMIT_EXE_NYRT:-$NYASH_ROOT/target/release}"
  local work rc=0

  if [ ! -f "$input_mir" ] || [ ! -x "$compiler" ]; then
    test_fail "$case_name: missing MIR fixture or native compiler"
    return 2
  fi
  work="$(mktemp -d)" || return $?
  trap 'rm -rf "$work"' EXIT

  if ! timeout 120 "$compiler" --in "$input_mir" --emit exe --nyrt "$runtime_dir" --out "$work/program"; then
    test_fail "$case_name: native EXE build failed"
    return 1
  fi

  timeout 120 "$work/program" >"$work/run.log" 2>&1 || rc=$?
  if [ "$rc" -ne "$expected_rc" ]; then
    cat "$work/run.log" >&2
    test_fail "$case_name: expected exit=$expected_rc, got $rc"
    return 1
  fi

  test_pass "$case_name: native EXE exit=$expected_rc"
)
