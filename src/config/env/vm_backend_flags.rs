//! VM and backend-related environment flags
//!
//! This module groups all VM execution and backend selection flags.
//! Use this for IDE autocomplete to discover VM/backend flags easily.

use super::{env_bool, env_flag, warn_alias_once};

#[cfg(not(debug_assertions))]
static VM_COMPAT_FALLBACK_ALLOWED_CACHE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(2);

// ---- LLVM harness toggle (llvmlite) ----
pub(crate) fn llvm_harness_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_LLVM_USE_HARNESS")
}

fn llvm_harness_flag() -> Option<bool> {
    llvm_harness_env()
        .ok()
        .as_deref()
        .map(super::env_value_is_enabled)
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
    super::env_string("NYASH_LLVM_PIPELINE_REPORT_OUT")
}

pub(crate) const DEFAULT_LLVM_OPT_LEVEL: &str = "1";

fn nyash_llvm_opt_level_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_LLVM_OPT_LEVEL")
}

fn hako_llvm_opt_level_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_LLVM_OPT_LEVEL")
}

/// LLVM opt level (primary: NYASH_LLVM_OPT_LEVEL; alias: HAKO_LLVM_OPT_LEVEL)
/// Returns string level (e.g., "0", "1", ...). Default: "1" when unset.
pub fn llvm_opt_level() -> String {
    if let Some(v) = nyash_llvm_opt_level_env().ok() {
        return v;
    }
    if let Some(v) = hako_llvm_opt_level_env().ok() {
        warn_alias_once("HAKO_LLVM_OPT_LEVEL", "NYASH_LLVM_OPT_LEVEL");
        return v;
    }
    DEFAULT_LLVM_OPT_LEVEL.to_string()
}

/// Raw opt level env (if set via NYASH_LLVM_OPT_LEVEL or HAKO_LLVM_OPT_LEVEL).
pub fn llvm_opt_level_env() -> Option<String> {
    nyash_llvm_opt_level_env()
        .ok()
        .or_else(|| hako_llvm_opt_level_env().ok())
}

pub(crate) fn llvm_compat_opt_level_env() -> Option<String> {
    hako_llvm_opt_level_env()
        .ok()
        .or_else(|| nyash_llvm_opt_level_env().ok())
}

/// Raw opt level envs (HAKO first, NYASH second) for diagnostics.
pub fn llvm_opt_level_envs() -> (Option<String>, Option<String>) {
    (
        hako_llvm_opt_level_env().ok(),
        nyash_llvm_opt_level_env().ok(),
    )
}

/// (Deprecated) use dispatch-based VM route; currently disabled.
pub fn vm_use_dispatch() -> bool {
    false
}

/// Force the runner-side compat fallback interpreter lane.
///
/// This is the route-orchestrator switch for `vm-compat-fallback`.
/// It is intentionally distinct from the kernel-side
/// `vm_compat_fallback_allowed()` policy below.
#[inline(always)]
pub fn vm_force_compat_fallback_interpreter() -> bool {
    env_bool("NYASH_VM_USE_FALLBACK")
}

/// Legacy alias kept for older callers that still say "use fallback".
#[inline(always)]
pub fn vm_use_fallback() -> bool {
    vm_force_compat_fallback_interpreter()
}

/// Compat fallback policy shared by runtime/kernel internals.
///
/// Contract:
/// - `NYASH_VM_USE_FALLBACK=0` => compat fallback prohibited
/// - otherwise => compat fallback allowed by policy (subject to additional gates)
#[inline(always)]
pub fn vm_compat_fallback_allowed() -> bool {
    #[cfg(debug_assertions)]
    {
        std::env::var("NYASH_VM_USE_FALLBACK").ok().as_deref() != Some("0")
    }
    #[cfg(not(debug_assertions))]
    {
        match VM_COMPAT_FALLBACK_ALLOWED_CACHE.load(std::sync::atomic::Ordering::Relaxed) {
            0 => false,
            1 => true,
            _ => {
                let allowed = std::env::var("NYASH_VM_USE_FALLBACK").ok().as_deref() != Some("0");
                VM_COMPAT_FALLBACK_ALLOWED_CACHE
                    .store(allowed as u8, std::sync::atomic::Ordering::Relaxed);
                allowed
            }
        }
    }
}

/// Trace VM route selection decisions.
#[inline(always)]
pub fn vm_route_trace() -> bool {
    env_bool("NYASH_VM_ROUTE_TRACE")
}

/// VM fast-path mode (hot-path oriented execution behavior).
pub fn vm_fast_enabled() -> bool {
    env_bool("NYASH_VM_FAST")
}

/// VM fast register-file mode (bench/profile only).
/// Uses a dense ValueId-indexed slot vector for register writes/reads on hot paths.
pub fn vm_fast_regfile_enabled() -> bool {
    env_bool("NYASH_VM_FAST_REGFILE")
}

pub(crate) fn vm_trace_requested() -> bool {
    super::env_bool("NYASH_VM_TRACE")
}

pub(crate) fn vm_trace_exec_requested() -> bool {
    super::env_bool("NYASH_VM_TRACE_EXEC")
}

pub(crate) fn vm_trace_log_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_VM_TRACE_LOG")
}

/// VM trace for instruction-level diagnostics.
pub fn vm_trace_enabled() -> bool {
    vm_trace_requested() || vm_trace_exec_requested()
}

/// VM trace for PHI diagnostics.
pub fn vm_trace_phi_enabled() -> bool {
    env_bool("NYASH_VM_TRACE_PHI")
}

/// Lightweight VM execution counters output (inst/branch/compare).
pub fn vm_stats_enabled() -> bool {
    env_bool("NYASH_VM_STATS")
}

/// Box-level trace output toggle.
pub fn vm_box_trace_enabled() -> bool {
    env_bool("NYASH_BOX_TRACE")
}

pub(crate) fn vm_tolerate_void_requested() -> bool {
    env_bool("NYASH_VM_TOLERATE_VOID")
}

pub(crate) fn phi_verify_enabled() -> bool {
    env_bool("HAKO_PHI_VERIFY") || env_bool("NYASH_PHI_VERIFY")
}

/// Dev-time tolerance for undefined/void-like arithmetic and compare behavior.
pub fn vm_tolerate_void_enabled() -> bool {
    vm_tolerate_void_requested() || phi_verify_enabled()
}

/// PHI safety valve: allow undefined PHI input as Void.
pub fn vm_phi_tolerate_undefined_enabled() -> bool {
    env_bool("NYASH_VM_PHI_TOLERATE_UNDEFINED")
}

/// PHI strict mode (default ON). Respects HAKO alias first for compatibility.
pub fn vm_phi_strict_enabled() -> bool {
    if std::env::var("HAKO_VM_PHI_STRICT").is_ok() {
        return env_bool("HAKO_VM_PHI_STRICT");
    }
    if std::env::var("NYASH_VM_PHI_STRICT").is_ok() {
        return env_bool("NYASH_VM_PHI_STRICT");
    }
    true
}

/// Emit concise VM error location lines.
pub fn vm_error_loc_enabled() -> bool {
    env_bool("HAKO_VM_ERROR_LOC")
}

/// Whether VM should capture last-instruction context for diagnostics.
pub fn vm_capture_last_inst_enabled() -> bool {
    vm_error_loc_enabled()
        || crate::config::env::joinir_dev::debug_enabled()
        || vm_trace_enabled()
        || vm_trace_phi_enabled()
        || !vm_fast_enabled()
}

/// Prefer the vm-hako reference/conformance lane when strict/dev gate is active.
///
/// Default: ON under strict/dev gate.
/// Override: `NYASH_VM_HAKO_PREFER_STRICT_DEV=0|1`.
pub fn vm_hako_prefer_strict_dev() -> bool {
    if let Some(v) = env_flag("NYASH_VM_HAKO_PREFER_STRICT_DEV") {
        return v;
    }
    crate::config::env::joinir_dev::strict_enabled() || crate::config::env::joinir_dev_enabled()
}

/// Policy: allow VM to fallback-dispatch user Instance BoxCall (dev only by default).
/// - prod: default false (disallow)
/// - dev/ci: default true (allow, with WARN)
/// Override with NYASH_VM_USER_INSTANCE_BOXCALL={0|1}
pub fn vm_allow_user_instance_boxcall() -> bool {
    if let Some(v) = env_flag("NYASH_VM_USER_INSTANCE_BOXCALL") {
        return v;
    }
    !using_is_prod()
}

// Import using profile functions needed for vm_allow_user_instance_boxcall
fn using_is_prod() -> bool {
    crate::config::env::using_profile().eq_ignore_ascii_case("prod")
}

pub fn nyvm_bridge_early_phi_materialize() -> bool {
    env_flag("HAKO_BRIDGE_EARLY_PHI_MATERIALIZE")
        .or_else(|| env_flag("NYASH_BRIDGE_EARLY_PHI_MATERIALIZE"))
        .unwrap_or(false)
}

pub fn nyvm_v1_downconvert() -> bool {
    env_flag("HAKO_NYVM_V1_DOWNCONVERT")
        .or_else(|| env_flag("NYASH_NYVM_V1_DOWNCONVERT"))
        .unwrap_or(false)
}

/// Gate‑C(Core) strict OOB handling: when enabled, any observed OOB tag
/// (emitted by runtime during ArrayBox get/set with HAKO_OOB_STRICT=1) should
/// cause non‑zero exit at the end of JSON→VM execution.
pub fn oob_strict_fail() -> bool {
    env_flag("HAKO_OOB_STRICT_FAIL")
        .or_else(|| env_flag("NYASH_OOB_STRICT_FAIL"))
        .unwrap_or(false)
}

/// Primary verification route: return true when Hakorune VM is requested as primary.
/// Accepts HAKO_VERIFY_PRIMARY=hakovm (preferred) or legacy HAKO_ROUTE_HAKOVM=1 (deprecated, warns).
pub fn verify_primary_is_hakovm() -> bool {
    if std::env::var("HAKO_VERIFY_PRIMARY").ok().as_deref() == Some("hakovm") {
        return true;
    }
    if env_bool("HAKO_ROUTE_HAKOVM") {
        warn_alias_once("HAKO_ROUTE_HAKOVM", "HAKO_VERIFY_PRIMARY=hakovm");
        return true;
    }
    false
}
