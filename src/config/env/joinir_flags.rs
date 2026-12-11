//! JoinIR-related environment flags
//!
//! This module groups all JoinIR feature flags and environment variable controls.
//! Use this for IDE autocomplete to discover JoinIR flags easily.

use hakorune_runtime::config::env::{env_bool, warn_alias_once};

// ---- Phase 29/30 JoinIR toggles ----
/// Phase 33-8: JoinIR debug log level (0-3)
/// - 0: No logs (default)
/// - 1: Basic logs (which functions were lowered)
/// - 2: Route/shape matching details (CFG analysis)
/// - 3: Full dump (all variables, all instructions)
pub fn joinir_debug_level() -> u8 {
    // Primary: HAKO_JOINIR_DEBUG
    if let Ok(v) = std::env::var("HAKO_JOINIR_DEBUG") {
        return v.parse().unwrap_or(0);
    }
    // Fallback: NYASH_JOINIR_DEBUG (deprecated)
    if let Ok(v) = std::env::var("NYASH_JOINIR_DEBUG") {
        warn_alias_once("NYASH_JOINIR_DEBUG", "HAKO_JOINIR_DEBUG");
        return v.parse().unwrap_or(0);
    }
    0
}

/// JoinIR plan trace / debug logging enabled (SSOT).
///
/// This is a level-based check (0 disables logs) and is equivalent to
/// `joinir_dev::debug_enabled()`.
pub fn joinir_trace_enabled() -> bool {
    joinir_debug_level() > 0
}

/// Dev-only convenience switch to bundle experimental JoinIR knobs.
/// - NYASH_JOINIR_DEV=1 enables
/// - Otherwise inherits from joinir_debug_level()>0 (opt-in debug)
pub fn joinir_dev_enabled() -> bool {
    env_bool("NYASH_JOINIR_DEV") || joinir_debug_level() > 0
}

/// LoopForm normalize flag (NYASH_LOOPFORM_NORMALIZE=1).
pub fn loopform_normalize() -> bool {
    std::env::var("NYASH_LOOPFORM_NORMALIZE").ok().as_deref() == Some("1")
}

/// JoinIR debug logging enabled check (SSOT).
///
/// Uses the numeric debug level:
/// - `HAKO_JOINIR_DEBUG=0` disables logs
/// - `HAKO_JOINIR_DEBUG=1..` enables logs
///
/// Legacy alias: `NYASH_JOINIR_DEBUG` (deprecated).
pub fn is_joinir_debug() -> bool {
    joinir_debug_level() > 0
}
