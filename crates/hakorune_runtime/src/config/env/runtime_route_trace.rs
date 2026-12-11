//! Runtime dispatch diagnostics.

use super::env_bool;

/// Trace runtime string dispatch through its existing diagnostic flag.
#[inline(always)]
pub fn runtime_route_trace() -> bool {
    env_bool("NYASH_VM_ROUTE_TRACE")
}
