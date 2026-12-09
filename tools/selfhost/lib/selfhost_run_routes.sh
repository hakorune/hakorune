#!/usr/bin/env bash
# selfhost_run_routes.sh — route execution helpers for selfhost/run.sh
#
# Purpose:
# - Own the gate/runtime/direct/steady-state route bodies.
# - Keep selfhost/run.sh focused on parsing and thin dispatch only.

STEADY_STATE_SCRIPT="${STEADY_STATE_SCRIPT:-$NYASH_ROOT/tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_steady_state_vm.sh}"

resolve_path() {
  local candidate="$1"
  if [[ "$candidate" == /* ]]; then
    echo "$candidate"
  else
    echo "$NYASH_ROOT/$candidate"
  fi
}

emit_runtime_route_tag() {
  local mode="$1"
  local source="$2"
  echo "[selfhost/route] id=SH-RUNTIME-SELFHOST mode=$mode source=$source" >&2
}

run_gate() {
  echo "[selfhost/run] the legacy planner VM gate is retired" >&2
  return 1
}

run_runtime() (
  if [ "$runtime_mode" != "exe" ]; then
    echo "[selfhost/run] the compatibility runtime route is retired" >&2
    return 1
  fi
  if [ ! -x "$NYASH_BIN" ]; then
    echo "[selfhost/run] Hakorune binary not found/executable: $NYASH_BIN (set NYASH_BIN for compatibility override)" >&2
    return 2
  fi

  local input_file work
  local runtime_dir="${NYASH_EMIT_EXE_NYRT:-$NYASH_ROOT/target/release}"
  input_file="$(resolve_path "$runtime_input")"
  if [ ! -f "$input_file" ]; then
    echo "[selfhost/run] runtime input not found: $input_file" >&2
    return 2
  fi
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT

  local -a limit=() emit_limit=()
  if [ -n "$timeout_secs" ]; then
    limit=(timeout "$timeout_secs")
    emit_limit=("${limit[@]}")
  fi
  if [ -n "$timeout_ms" ]; then
    if ! [[ "$timeout_ms" =~ ^[0-9]+$ ]]; then
      echo "[selfhost/run] --timeout-ms must be a nonnegative integer: $timeout_ms" >&2
      return 2
    fi
    local ms=$((10#$timeout_ms))
    if (( ms > 0 )); then
      local duration
      printf -v duration '%d.%03ds' "$((ms / 1000))" "$((ms % 1000))"
      emit_limit+=(timeout "$duration")
    fi
  fi

  emit_runtime_route_tag pipeline-entry "$(basename "$input_file")"
  emit_runtime_route_tag mainline "$(basename "$input_file")"
  "${emit_limit[@]}" "$NYASH_BIN" --backend mir --verify --emit-exe "$work/program" \
    --emit-exe-nyrt "$runtime_dir" "$input_file" || return $?
  "${limit[@]}" "$work/program"
)

run_direct() {
  echo "[selfhost/run] the legacy compiler VM proof route is retired" >&2
  return 1
}

run_steady_state() {
  if [ ! -f "$STEADY_STATE_SCRIPT" ]; then
    echo "[selfhost/run] steady-state script not found: $STEADY_STATE_SCRIPT" >&2
    exit 2
  fi

  local -a args
  args=()
  if [ "$steady_with_runtime_parity" = "1" ]; then
    args+=(--with-runtime-parity)
  fi
  if [ "$steady_no_collect_blocker" = "1" ]; then
    args+=(--no-collect-blocker)
  fi
  if [ "$steady_quiet" = "1" ]; then
    args+=(--quiet)
  fi
  if [ "$steady_cleanup_old_logs" = "1" ]; then
    args+=(--cleanup-old-logs)
  fi

  echo "[selfhost/run] mode=steady-state with_runtime_parity=$steady_with_runtime_parity no_collect_blocker=$steady_no_collect_blocker quiet=$steady_quiet cleanup_old_logs=$steady_cleanup_old_logs" >&2
  bash "$STEADY_STATE_SCRIPT" "${args[@]}"
}
