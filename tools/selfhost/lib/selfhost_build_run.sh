#!/usr/bin/env bash
# Build the existing direct EXE artifact for --run and return its exit value.

run_requested_direct_exe() (
  local work rc=0
  work="$(mktemp -d)" || return $?
  trap 'rm -rf "$work"' EXIT

  if [ -n "$MIR_IN" ]; then
    emit_exe_from_source_mir_direct "$work/program" || return $?
  else
    if [ -n "$MIR_OUT" ]; then
      emit_mir_json_from_source "$MIR_OUT" || return $?
    fi
    "$BIN" --backend mir --verify --emit-exe "$work/program" \
      --emit-exe-nyrt "${NYRT_DIR_ARG:-${NYASH_EMIT_EXE_NYRT:-$ROOT/target/release}}" "$IN" || return $?
  fi
  selfhost_phase_start "selfhost.run"
  NYASH_QUIET=1 HAKO_QUIET=1 NYASH_CLI_VERBOSE=0 NYASH_NYRT_SILENT_RESULT=1 \
    "$work/program" >/dev/null 2>&1 || rc=$?
  if [ "$rc" -eq 0 ]; then
    selfhost_phase_done "selfhost.run"
  else
    selfhost_phase_fail "selfhost.run" "$rc"
  fi
  return "$rc"
)
