#!/usr/bin/env bash
# Shared helper for guard scripts that need several cargo test filters.
#
# Call after cd-ing to the repository root. Quick first-row guards select
# library unit tests in the root package or the shared runtime package.
# Keep filters narrow enough that the guard still documents exactly which
# contract family it owns.
#
# Tests already recorded in the selected package's accepted failure inventory
# are known baseline debt (repo rule: classified debt is non-blocking). When a
# filter would match such a test, the test is skipped via --skip and the skip is
# echoed, so coverage restores itself automatically once the debt is repaid.
# Tests that are red but NOT in the baseline still fail the guard normally.

# Reuse the known-red baseline's root-library build and the RawArray
# acceptance pack's kernel build. Keep their package opt-level override.
cargo_guard_test_quick() {
  CARGO_INCREMENTAL=0 cargo test -q --profile quick \
    --config profile.quick.package.nyash-rust.opt-level=0 "$@"
}

run_cargo_test_filter_group() {
  local tag="$1"
  local label="$2"
  shift 2
  local package=() failures="tools/checks/manifests/cargo_lib_red_baseline.failures.txt"
  if [[ "${1:-}" == "--runtime" ]]; then
    package=(-p hakorune-runtime)
    failures="tools/checks/manifests/cargo_runtime_lib_red_baseline.failures.txt"
    shift
  fi

  echo "[${tag}] --- ${label} ---"
  local filter
  for filter in "$@"; do
    local skips=()
    if [[ -f "$failures" ]]; then
      local red
      while IFS= read -r red; do
        [[ -z "$red" ]] && continue
        if [[ "$red" == *"$filter"* ]]; then
          echo "[${tag}] skipping known-baseline-debt test: ${red}"
          skips+=(--skip "$red")
        fi
      done < "$failures"
    fi
    echo "[${tag}] >>> quick lib test filter: ${filter}"
    cargo_guard_test_quick --lib "${package[@]}" "$filter" -- --nocapture ${skips[@]+"${skips[@]}"}
  done
}
