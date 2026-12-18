//! VM and backend-related environment flags
//!
//! This module groups all VM execution and backend selection flags.
//! Use this for IDE autocomplete to discover VM/backend flags easily.

use hakorune_runtime::config::env::{env_bool, env_flag, warn_alias_once};

// ---- LLVM harness toggle (llvmlite) ----
pub fn llvm_harness_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_LLVM_USE_HARNESS")
}

fn llvm_harness_flag() -> Option<bool> {
    llvm_harness_env()
        .ok()
        .as_deref()
        .map(hakorune_runtime::config::env::env_value_is_enabled)
}

pub fn llvm_use_harness() -> bool {
    // Legacy compat hint for harness execution/replay lanes.
    // Daily object emit no longer reads this as the mainline owner gate.
    if let Some(v) = llvm_harness_flag() {
        return v;
    }
    // Fallback to alias (with deprecation warning)
    if let Some(v) = env_flag("HAKO_LLVM_USE_HARNESS") {
        warn_alias_once("HAKO_LLVM_USE_HARNESS", "NYASH_LLVM_USE_HARNESS");
        return v;
    }
    true // legacy default remains ON for surviving harness keep callers
}

/// Primary-only harness request gate used by the retained fallback contract.
/// This intentionally does not include the deprecated alias or the default.
pub fn llvm_harness_primary_requested() -> bool {
    llvm_harness_flag().unwrap_or(false)
}

/// Preserve the legacy child NyRT-precheck rule for the retained harness.
/// Unlike boolean selection, only the literal primary value `1` bypasses the
/// runner-side precheck.
pub fn llvm_harness_child_nyrt_precheck_bypass() -> bool {
    llvm_harness_env().ok().as_deref() == Some("1")
}

/// Optional dynamic LLVM pipeline report output path.
///
/// This is diagnostic-only and unset by default.
pub fn llvm_pipeline_report_out() -> Option<String> {
    hakorune_runtime::config::env::env_string("NYASH_LLVM_PIPELINE_REPORT_OUT")
}

pub const DEFAULT_LLVM_OPT_LEVEL: &str = "1";

fn nyash_llvm_opt_level_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_LLVM_OPT_LEVEL")
}

fn hako_llvm_opt_level_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_LLVM_OPT_LEVEL")
}

/// Raw opt level envs (HAKO first, NYASH second) for diagnostics.
pub fn llvm_opt_level_envs() -> (Option<String>, Option<String>) {
    (
        hako_llvm_opt_level_env().ok(),
        nyash_llvm_opt_level_env().ok(),
    )
}

pub fn phi_verify_enabled() -> bool {
    env_bool("HAKO_PHI_VERIFY") || env_bool("NYASH_PHI_VERIFY")
}
