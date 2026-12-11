//! MIR-related environment flags
//!
//! This module groups all MIR feature flags and environment variable controls.
//! Use this for IDE autocomplete to discover MIR flags easily.

use hakorune_runtime::config::env::env_bool;

// ---- MIR PHI / PHI-less (edge-copy) mode ----
/// Enable MIR PHI non-generation for Bridge compatibility mode only.
/// フェーズM.2: MirBuilder/LoopBuilderでPHI統一済み、Bridge層の互換性制御のみ
/// Default: PHI-ON (Phase 15 direction), override with NYASH_MIR_NO_PHI=1
pub fn mir_no_phi() -> bool {
    env_bool("NYASH_MIR_NO_PHI")
}

/// Global PHI type inference debug (set to any value to enable)
pub fn phi_global_debug_enabled() -> bool {
    std::env::var("NYASH_PHI_GLOBAL_DEBUG").is_ok()
}

// ---- Optimizer diagnostics ----
pub fn opt_diag() -> bool {
    std::env::var("NYASH_OPT_DIAG").is_ok()
}

pub fn opt_diag_forbid_legacy() -> bool {
    std::env::var("NYASH_OPT_DIAG_FORBID_LEGACY").is_ok()
}

pub fn opt_diag_fail() -> bool {
    std::env::var("NYASH_OPT_DIAG_FAIL").is_ok()
}

pub fn binop_reprop_debug_enabled() -> bool {
    env_bool("NYASH_BINOP_REPROP_DEBUG")
}

// ---- Rewriter flags (optimizer transforms)
pub fn rewrite_debug() -> bool {
    std::env::var("NYASH_REWRITE_DEBUG").ok().as_deref() == Some("1")
}

pub fn rewrite_future() -> bool {
    std::env::var("NYASH_REWRITE_FUTURE").ok().as_deref() == Some("1")
}

// ---- Operator Boxes adopt defaults ----

// ---- Null/Missing Boxes (dev-only observe → adopt) ----
