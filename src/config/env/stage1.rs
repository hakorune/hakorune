//! Phase-1 compatibility / selfhost CLI environment helpers (SSOT).

use hakorune_runtime::config::env::{env_bool, env_value_is_enabled};

/// Primary toggle: enable phase-1 compatibility stub routing.
pub fn enabled() -> bool {
    env_bool("NYASH_USE_STAGE1_CLI")
        || env_bool("HAKO_STAGE1_ENABLE")
        || emit_program_json_env()
            .ok()
            .as_deref()
            .is_some_and(env_value_is_enabled)
        || emit_mir_json_env()
            .ok()
            .as_deref()
            .is_some_and(env_value_is_enabled)
}

/// Recursion guard when the phase-1 compatibility stub calls back into the runner.
pub fn child_invocation() -> bool {
    stage1_cli_child_env()
        .ok()
        .as_deref()
        .is_some_and(env_value_is_enabled)
}

/// Phase-1 compatibility mode hint (emit-program / emit-mir / run).
pub fn mode() -> Option<String> {
    if let Some(m) = hako_stage1_mode_env()
        .ok()
        .or_else(|| nyash_stage1_mode_env().ok())
    {
        let trimmed = m.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_ascii_lowercase().replace('_', "-"));
        }
    }
    if emit_program_json_env().ok().as_deref() == Some("1") {
        return Some("emit-program".into());
    }
    if emit_mir_json_env().ok().as_deref() == Some("1") {
        return Some("emit-mir".into());
    }
    if std::env::var("STAGE1_EMIT_PROGRAM_JSON").ok().as_deref() == Some("1") {
        return Some("emit-program".into());
    }
    if std::env::var("STAGE1_EMIT_MIR_JSON").ok().as_deref() == Some("1") {
        return Some("emit-mir".into());
    }
    if enabled() {
        return Some("run".into());
    }
    None
}

/// True when phase-1 compatibility should emit Program(JSON v0).
pub fn emit_program_json() -> bool {
    matches!(
        mode().as_deref(),
        Some("emit-program" | "emit-program-json")
    )
}

/// True when phase-1 compatibility should emit MIR(JSON).
pub fn emit_mir_json() -> bool {
    matches!(mode().as_deref(), Some("emit-mir" | "emit-mir-json"))
}

pub fn nyash_stage1_input_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_STAGE1_INPUT")
}

pub fn hako_stage1_input_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGE1_INPUT")
}

pub fn stage1_input_env() -> Result<String, std::env::VarError> {
    std::env::var("STAGE1_INPUT")
}

pub fn hako_stage1_mode_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGE1_MODE")
}

pub fn nyash_stage1_mode_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_STAGE1_MODE")
}

pub fn stage1_cli_child_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_STAGE1_CLI_CHILD")
}

pub fn emit_mir_json_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_EMIT_MIR_JSON")
}

pub fn emit_program_json_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_EMIT_PROGRAM_JSON")
}

pub fn stage1_apply_usings_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGE1_APPLY_USINGS")
}

pub fn stageb_apply_usings_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGEB_APPLY_USINGS")
}

pub fn stage1_modules_list_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGE1_MODULES_LIST")
}

pub fn stageb_modules_list_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGEB_MODULES_LIST")
}

pub fn stage1_module_roots_list_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGE1_MODULE_ROOTS_LIST")
}

pub fn stageb_module_roots_list_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_STAGEB_MODULE_ROOTS_LIST")
}

pub fn apply_usings_hint() -> Option<String> {
    non_empty_env(stage1_apply_usings_env()).or_else(|| non_empty_env(stageb_apply_usings_env()))
}

pub fn modules_list_hint() -> Option<String> {
    non_empty_env(stage1_modules_list_env()).or_else(|| non_empty_env(stageb_modules_list_env()))
}

pub fn module_roots_list_hint() -> Option<String> {
    non_empty_env(stage1_module_roots_list_env())
        .or_else(|| non_empty_env(stageb_module_roots_list_env()))
}

fn non_empty_env(value: Result<String, std::env::VarError>) -> Option<String> {
    value.ok().filter(|value| !value.trim().is_empty())
}

/// Input source path passed to the phase-1 compatibility stub (aliases included).
pub fn input_path() -> Option<String> {
    hako_stage1_input_env()
        .ok()
        .or_else(|| nyash_stage1_input_env().ok())
        .or_else(|| std::env::var("STAGE1_SOURCE").ok())
        .or_else(|| stage1_input_env().ok())
}

pub fn nyash_stage1_program_json_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_STAGE1_PROGRAM_JSON")
}

/// Program(JSON v0) path for phase-1 compatibility emit-mir mode (aliases included).
pub fn program_json_path() -> Option<String> {
    std::env::var("HAKO_STAGE1_PROGRAM_JSON")
        .ok()
        .or_else(|| nyash_stage1_program_json_env().ok())
        .or_else(|| std::env::var("STAGE1_PROGRAM_JSON").ok())
}

pub fn nyash_stage1_backend_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_STAGE1_BACKEND")
}

pub fn stage1_backend_env() -> Result<String, std::env::VarError> {
    std::env::var("STAGE1_BACKEND")
}

/// Backend hint for phase-1 compatibility run mode (aliases included).
pub fn backend_hint() -> Option<String> {
    std::env::var("HAKO_STAGE1_BACKEND")
        .ok()
        .or_else(|| nyash_stage1_backend_env().ok())
        .or_else(|| stage1_backend_env().ok())
}

pub fn stage1_cli_entry_env() -> Result<String, std::env::VarError> {
    std::env::var("STAGE1_CLI_ENTRY")
}

pub fn hakorune_stage1_entry_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKORUNE_STAGE1_ENTRY")
}

pub fn entry_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_ENTRY")
}

/// Optional override for phase-1 compatibility CLI entry path.
pub fn entry_override() -> Option<String> {
    stage1_cli_entry_env()
        .ok()
        .or_else(|| hakorune_stage1_entry_env().ok())
}

pub fn program_json_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_PROGRAM_JSON")
}

pub fn program_json_file_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_PROGRAM_JSON_FILE")
}

pub fn script_args_json_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_SCRIPT_ARGS_JSON")
}

/// Optional phase-1 compatibility child args (passed through to stub).
pub fn child_args_env() -> Option<String> {
    script_args_json_env().ok()
}

/// Phase-1 compatibility debug flag (verbose child stderr).
pub fn debug() -> bool {
    std::env::var("STAGE1_CLI_DEBUG").ok().as_deref() == Some("1")
}

fn parse_bool_override(raw: String) -> Option<bool> {
    let trimmed = raw.trim().to_ascii_lowercase();
    match trimmed.as_str() {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    }
}

/// Shared binary-only direct route override.
///
/// - `Some(true)`: force binary-only direct route.
/// - `Some(false)`: disable binary-only direct route.
/// - `None`: no override (mainline default keeps direct route OFF).
pub fn binary_only_direct_override() -> Option<bool> {
    std::env::var("NYASH_STAGE1_BINARY_ONLY_DIRECT")
        .ok()
        .and_then(parse_bool_override)
}

/// Run-specific binary-only direct route override.
///
/// Precedence:
/// 1) `NYASH_STAGE1_BINARY_ONLY_RUN_DIRECT`
/// 2) `NYASH_STAGE1_BINARY_ONLY_DIRECT`
/// 3) no override (`None`, mainline default keeps direct route OFF)
pub fn binary_only_run_direct_override() -> Option<bool> {
    std::env::var("NYASH_STAGE1_BINARY_ONLY_RUN_DIRECT")
        .ok()
        .and_then(parse_bool_override)
        .or_else(binary_only_direct_override)
}

/// Effective toggle for emit-mir binary-only direct route.
/// Mainline default is OFF unless explicit override is set to true.
pub fn binary_only_emit_direct_enabled() -> bool {
    binary_only_direct_override().unwrap_or(false)
}

/// Effective toggle for run-mode binary-only direct route.
/// Mainline default is OFF unless explicit override is set to true.
pub fn binary_only_run_direct_enabled() -> bool {
    binary_only_run_direct_override().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hakorune_runtime::config::env::nyrt::{
        nyrt_entry_path_prep_mode, nyrt_gc_alloc_threshold_bytes,
        nyrt_gc_collect_alloc_bytes, nyrt_gc_collect_sp_interval, nyrt_gc_metrics_json_enabled,
        nyrt_gc_metrics_text_enabled, nyrt_llvm_auto_safepoint_enabled, nyrt_minimal_startup_enabled,
        nyrt_plugin_host_mode, nyrt_ring0_init_mode, nyrt_runtime_build_mode, nyrt_runtime_hooks_mode,
        nyrt_silent_result_enabled, nyrt_silent_result_present, NyrtAutoOffMode,
    };
    #[test]
    fn nyrt_silent_result_helper_tracks_presence_and_truthiness() {
        let _env = hakorune_runtime::test_support::ScopedTestConfig::apply(&[("NYASH_NYRT_SILENT_RESULT", None)]);

        assert!(!nyrt_silent_result_present());
        assert!(!nyrt_silent_result_enabled());

        std::env::set_var("NYASH_NYRT_SILENT_RESULT", "1");
        assert!(nyrt_silent_result_present());
        assert!(nyrt_silent_result_enabled());
    }

    #[test]
    fn nyrt_gc_metrics_helpers_track_shared_cluster_values() {
        let _env = hakorune_runtime::test_support::ScopedTestConfig::apply(&[
            ("NYASH_GC_METRICS_JSON", None),
            ("NYASH_GC_METRICS", None),
            ("NYASH_GC_COLLECT_SP", None),
            ("NYASH_GC_COLLECT_ALLOC", None),
            ("NYASH_LLVM_AUTO_SAFEPOINT", None),
            ("NYASH_GC_ALLOC_THRESHOLD", None),
        ]);

        assert!(!nyrt_gc_metrics_json_enabled());
        assert!(!nyrt_gc_metrics_text_enabled());
        assert_eq!(nyrt_gc_collect_sp_interval(), None);
        assert_eq!(nyrt_gc_collect_alloc_bytes(), None);
        assert!(!nyrt_llvm_auto_safepoint_enabled());
        assert_eq!(nyrt_gc_alloc_threshold_bytes(), None);

        std::env::set_var("NYASH_GC_METRICS_JSON", "1");
        std::env::set_var("NYASH_GC_METRICS", "1");
        std::env::set_var("NYASH_GC_COLLECT_SP", "11");
        std::env::set_var("NYASH_GC_COLLECT_ALLOC", "22");
        std::env::set_var("NYASH_LLVM_AUTO_SAFEPOINT", "1");
        std::env::set_var("NYASH_GC_ALLOC_THRESHOLD", "33");

        assert!(nyrt_gc_metrics_json_enabled());
        assert!(nyrt_gc_metrics_text_enabled());
        assert_eq!(nyrt_gc_collect_sp_interval(), Some(11));
        assert_eq!(nyrt_gc_collect_alloc_bytes(), Some(22));
        assert!(nyrt_llvm_auto_safepoint_enabled());
        assert_eq!(nyrt_gc_alloc_threshold_bytes(), Some(33));
    }

    #[test]
    fn nyrt_startup_mode_helpers_parse_auto_and_off_contracts() {
        let _env = hakorune_runtime::test_support::ScopedTestConfig::apply(&[
            ("HAKO_NYRT_PLUGIN_HOST", None),
            ("NYASH_NYRT_RUNTIME_HOOKS", None),
            ("NYASH_NYRT_RUNTIME_BUILD", None),
            ("NYASH_NYRT_ENTRY_PATH_PREP", None),
            ("NYASH_NYRT_RING0_INIT", None),
            ("NYASH_NYRT_MINIMAL_STARTUP", None),
        ]);

        assert!(matches!(
            nyrt_plugin_host_mode().expect("default plugin host mode"),
            NyrtAutoOffMode::Auto
        ));
        assert!(matches!(
            nyrt_runtime_hooks_mode().expect("default runtime hooks mode"),
            NyrtAutoOffMode::Auto
        ));
        assert!(matches!(
            nyrt_runtime_build_mode().expect("default runtime build mode"),
            NyrtAutoOffMode::Auto
        ));
        assert!(matches!(
            nyrt_entry_path_prep_mode().expect("default path prep mode"),
            NyrtAutoOffMode::Auto
        ));
        assert!(matches!(
            nyrt_ring0_init_mode().expect("default ring0 mode"),
            NyrtAutoOffMode::Auto
        ));
        assert!(!nyrt_minimal_startup_enabled());

        std::env::set_var("HAKO_NYRT_PLUGIN_HOST", "off");
        std::env::set_var("NYASH_NYRT_RUNTIME_HOOKS", "off");
        std::env::set_var("NYASH_NYRT_RUNTIME_BUILD", "off");
        std::env::set_var("NYASH_NYRT_ENTRY_PATH_PREP", "off");
        std::env::set_var("NYASH_NYRT_RING0_INIT", "off");
        std::env::set_var("NYASH_NYRT_MINIMAL_STARTUP", "1");

        assert!(matches!(
            nyrt_plugin_host_mode().expect("off plugin host mode"),
            NyrtAutoOffMode::Off
        ));
        assert!(matches!(
            nyrt_runtime_hooks_mode().expect("off runtime hooks mode"),
            NyrtAutoOffMode::Off
        ));
        assert!(matches!(
            nyrt_runtime_build_mode().expect("off runtime build mode"),
            NyrtAutoOffMode::Off
        ));
        assert!(matches!(
            nyrt_entry_path_prep_mode().expect("off path prep mode"),
            NyrtAutoOffMode::Off
        ));
        assert!(matches!(
            nyrt_ring0_init_mode().expect("off ring0 mode"),
            NyrtAutoOffMode::Off
        ));
        assert!(nyrt_minimal_startup_enabled());
    }
}
