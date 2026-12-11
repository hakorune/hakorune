//! NyRT startup settings shared with the compiler.

use super::{env_bool, mir_flags};

/// Shared auto/off mode for NyRT startup gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NyrtAutoOffMode {
    Auto,
    Off,
}

/// NyRT exact-EXE / phase-1 compatibility shared result-line toggle.
///
/// This is the P0 seam for `NYASH_NYRT_SILENT_RESULT`, shared by the NyRT
/// entry tail and the phase-1 compatibility bridge runtime defaults.
pub fn nyrt_silent_result_enabled() -> bool {
    env_bool("NYASH_NYRT_SILENT_RESULT")
}

/// Returns `true` when the shared silent-result toggle is already set in the
/// process environment.
pub fn nyrt_silent_result_present() -> bool {
    std::env::var("NYASH_NYRT_SILENT_RESULT").is_ok()
}

/// NyRT exact-EXE shared GC metrics JSON toggle.
pub fn nyrt_gc_metrics_json_enabled() -> bool {
    env_bool("NYASH_GC_METRICS_JSON")
}

/// NyRT exact-EXE shared GC metrics text toggle.
pub fn nyrt_gc_metrics_text_enabled() -> bool {
    mir_flags::gc_metrics()
}

/// NyRT exact-EXE shared safepoint collection interval.
pub fn nyrt_gc_collect_sp_interval() -> Option<u64> {
    mir_flags::gc_collect_sp_interval()
}

/// NyRT exact-EXE shared allocation-based collection threshold.
pub fn nyrt_gc_collect_alloc_bytes() -> Option<u64> {
    mir_flags::gc_collect_alloc_bytes()
}

/// NyRT exact-EXE shared auto-safepoint toggle.
pub fn nyrt_llvm_auto_safepoint_enabled() -> bool {
    env_bool("NYASH_LLVM_AUTO_SAFEPOINT")
}

/// NyRT exact-EXE shared GC allocation warning threshold.
pub fn nyrt_gc_alloc_threshold_bytes() -> Option<u64> {
    std::env::var("NYASH_GC_ALLOC_THRESHOLD").ok()?.parse().ok()
}

fn parse_nyrt_auto_off_mode(key: &str, contract_tag: &str) -> Result<NyrtAutoOffMode, String> {
    let Ok(raw) = std::env::var(key) else {
        return Ok(NyrtAutoOffMode::Auto);
    };
    let value = raw.trim();
    if value.is_empty()
        || value.eq_ignore_ascii_case("auto")
        || value.eq_ignore_ascii_case("on")
        || value.eq_ignore_ascii_case("1")
        || value.eq_ignore_ascii_case("true")
    {
        return Ok(NyrtAutoOffMode::Auto);
    }
    if value.eq_ignore_ascii_case("off")
        || value.eq_ignore_ascii_case("0")
        || value.eq_ignore_ascii_case("false")
        || value.eq_ignore_ascii_case("none")
    {
        return Ok(NyrtAutoOffMode::Off);
    }
    Err(format!(
        "{} expected=auto|on|1|true|off|0|false|none got={}",
        contract_tag, value
    ))
}

/// NyRT exact-EXE minimal-startup toggle.
pub fn nyrt_minimal_startup_enabled() -> bool {
    env_bool("NYASH_NYRT_MINIMAL_STARTUP")
}

/// NyRT exact-EXE plugin-host mode.
pub fn nyrt_plugin_host_mode() -> Result<NyrtAutoOffMode, String> {
    parse_nyrt_auto_off_mode(
        "HAKO_NYRT_PLUGIN_HOST",
        "[freeze:contract][nyrt/plugin-host-mode]",
    )
}

/// NyRT exact-EXE runtime-hooks publication mode.
pub fn nyrt_runtime_hooks_mode() -> Result<NyrtAutoOffMode, String> {
    parse_nyrt_auto_off_mode(
        "NYASH_NYRT_RUNTIME_HOOKS",
        "[freeze:contract][nyrt/runtime-hooks-mode]",
    )
}

/// NyRT exact-EXE runtime builder mode.
pub fn nyrt_runtime_build_mode() -> Result<NyrtAutoOffMode, String> {
    parse_nyrt_auto_off_mode(
        "NYASH_NYRT_RUNTIME_BUILD",
        "[freeze:contract][nyrt/runtime-build-mode]",
    )
}

/// NyRT exact-EXE executable-path preparation mode.
pub fn nyrt_entry_path_prep_mode() -> Result<NyrtAutoOffMode, String> {
    parse_nyrt_auto_off_mode(
        "NYASH_NYRT_ENTRY_PATH_PREP",
        "[freeze:contract][nyrt/entry-path-prep-mode]",
    )
}

/// NyRT exact-EXE ring0 bootstrap mode.
pub fn nyrt_ring0_init_mode() -> Result<NyrtAutoOffMode, String> {
    parse_nyrt_auto_off_mode(
        "NYASH_NYRT_RING0_INIT",
        "[freeze:contract][nyrt/ring0-init-mode]",
    )
}
