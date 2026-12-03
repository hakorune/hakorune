//! JoinIR development / experimental flags (SSOT).
//! Phase 72-C: Consolidate all NYASH_JOINIR_* dev flags through centralized helpers.

use crate::config::env::env_bool;

/// NYASH_JOINIR_MAINLINE_DEBUG=1 - Debug output for mainline JoinIR lowering
pub fn mainline_debug_enabled() -> bool {
    env_bool("NYASH_JOINIR_MAINLINE_DEBUG")
}

/// JoinIR debug output switch (compat).
///
/// - Primary: `HAKO_JOINIR_DEBUG=1..3` (recommended)
/// - Legacy: `NYASH_JOINIR_DEBUG=1` (deprecated, but still supported)
pub fn debug_enabled() -> bool {
    crate::config::env::joinir_trace_enabled()
}

pub(crate) fn strict_alias_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_JOINIR_STRICT")
}

pub(crate) fn planner_required_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_JOINIR_PLANNER_REQUIRED")
}

/// HAKO_JOINIR_STRICT=1 or NYASH_JOINIR_STRICT=1 - Strict validation mode
///
/// Phase 138-P2-A: Supports both HAKO_ and NYASH_ prefixes for compatibility
pub fn strict_enabled() -> bool {
    strict_alias_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
        || env_bool("NYASH_JOINIR_STRICT")
}

/// HAKO_JOINIR_PLANNER_REQUIRED=1 - Disallow legacy fallback when planner returns None (dev/strict gate only)
///
/// Default: OFF. Use in single-case / diagnostics gates to enforce "no silent fallback" without changing release behavior.
pub fn planner_required_enabled() -> bool {
    planner_required_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

pub fn strict_planner_required_debug_enabled() -> bool {
    strict_enabled() && planner_required_enabled() && debug_enabled()
}

/// Strict + planner_required gate mode (debug output may still be disabled).
///
/// Use this for "gate sentinel" logs that must appear in strict+planner_required
/// runs even when general debug output is turned off.
pub fn strict_planner_required_enabled() -> bool {
    strict_enabled() && planner_required_enabled()
}
