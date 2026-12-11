#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"
source tools/checks/lib/cargo_test_filter_group.sh

HOST_HANDLES_FILE="crates/hakorune_runtime/src/runtime/host_handles.rs"
HOST_HANDLES_CALL_LIFETIME_FILE="crates/hakorune_runtime/src/runtime/host_handles/call_lifetime.rs"
HOST_HANDLES_POLICY_FILE="crates/hakorune_runtime/src/runtime/host_handles_policy.rs"
ENV_FLAGS_FILE="crates/hakorune_runtime/src/config/env/helper_boundary_flags.rs"

echo "[k2-wide-hako-alloc-handle-policy] running handle reuse policy acceptance pack"
run_cargo_test_filter_group "k2-wide-hako-alloc-handle-policy" "parser/policy/registry acceptance" --runtime \
  host_handle_alloc_policy_invalid_value_panics \
  host_handles_
run_cargo_test_filter_group "k2-wide-hako-alloc-handle-policy" "compiler host bridge acceptance" \
  host_reverse_call_map_slots

echo "[k2-wide-hako-alloc-handle-policy] --- kernel/cache acceptance ---"
cargo_guard_test_quick --lib -p nyash_kernel cache_invalidates_on_drop_epoch_when_handle_is_reused -- --nocapture
cargo_guard_test_quick --lib -p nyash_kernel invalid_handle_short_circuits_all_routes -- --nocapture
cargo_guard_test_quick --lib -p nyash_kernel string_indexof_hh_cached_pair_route_roundtrip -- --nocapture

echo "[k2-wide-hako-alloc-handle-policy] --- policy/body route lock ---"
rg -F -q 'host_handles_policy::take_reusable_handle(policy_mode, &mut table.free)' "$HOST_HANDLES_FILE"
rg -F -q 'host_handles_policy::issue_fresh_handle(policy_mode, &mut table.next)' "$HOST_HANDLES_FILE"
rg -F -q 'host_handles_policy::recycle_handle(policy, &mut table.free, slot);' "$HOST_HANDLES_CALL_LIFETIME_FILE"
rg -F -q 'host_handles_policy_lifo_reuses_last_dropped_handle' "$HOST_HANDLES_POLICY_FILE"
rg -F -q 'host_handles_policy_none_disables_reuse' "$HOST_HANDLES_POLICY_FILE"
rg -F -q 'HostHandleAllocPolicyMode::Lifo' "$HOST_HANDLES_POLICY_FILE"
rg -F -q 'HostHandleAllocPolicyMode::None' "$HOST_HANDLES_POLICY_FILE"
rg -F -q 'fn host_handle_alloc_policy_invalid_value_panics()' "$ENV_FLAGS_FILE"

echo "[k2-wide-hako-alloc-handle-policy] ok"
