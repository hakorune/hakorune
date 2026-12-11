// Minimal CLI entry point for Hakorune.
// Delegates to the library crate (`nyash_rust`) for all functionality.

use nyash_rust::cli::CliConfig;
use nyash_rust::config::env as env_config;
use nyash_rust::runner::NyashRunner;

fn maybe_enable_stack_overflow_backtrace() {
    if hakorune_runtime::config::env::env_string("NYASH_DEBUG_STACK_OVERFLOW").as_deref() != Some("1") {
        return;
    }
    #[cfg(not(windows))]
    unsafe {
        let _ = backtrace_on_stack_overflow::enable();
    }
}

fn maybe_pin_program_json_from_file_env() {
    let current = env_config::program_json_env().unwrap_or_default();
    if !current.is_empty() {
        return;
    }
    let Ok(path) = env_config::program_json_file_env() else {
        return;
    };
    if path.is_empty() {
        return;
    }
    if let Ok(program_json) = std::fs::read_to_string(&path) {
        if !program_json.is_empty() {
            std::env::set_var("HAKO_PROGRAM_JSON", program_json);
        }
    }
}

fn maybe_pin_phase0_program_json_builder_env() {
    let has_program_json = env_config::program_json_env()
        .ok()
        .as_deref()
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let has_program_json_file = env_config::program_json_file_env()
        .ok()
        .as_deref()
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    if has_program_json || has_program_json_file {
        // Keep Phase-0 Program(JSON)->MIR on the legacy/static-box call surface.
        // Rust host-providers already pin this route to methodize=0.
        std::env::set_var("HAKO_MIR_BUILDER_METHODIZE", "0");

    }
}

fn invoked_as_legacy_nyash() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().and_then(|s| s.to_str()).map(str::to_owned))
        .map(|name| name.eq_ignore_ascii_case("nyash"))
        .unwrap_or(false)
}

/// Thin entry point - delegates to CLI parsing and runner execution
fn main() {
    // Optional: enable backtrace on stack overflow for deep debug runs.
    // Guarded by env to keep default behavior unchanged.
    maybe_enable_stack_overflow_backtrace();

    let verify_json = env_config::verify_json_env();
    if verify_json.is_some() && hakorune_runtime::config::env::env_bool("HAKO_VERIFY_V1_FORCE_HAKOVM") {
        eprintln!("[force-hv1/retired]");
        std::process::exit(1);
    }
    if let Some(json) = verify_json.filter(|_| env_config::verify_primary_is_hakovm()) {
        // Minimal runner (no plugin init here); config parse is cheap and has no side effects.
        let cfg = CliConfig::parse();
        let runner = NyashRunner::new(cfg);
        if hakorune_runtime::config::env::cli_verbose_enabled() {
            let ring0 = hakorune_runtime::runtime::get_global_ring0();
            ring0.log.debug("[hv1-direct] early-exit (main)");
        }
        let rc = nyash_rust::runner::core_executor::execute_json_artifact(&runner, &json);
        println!("{}", rc);
        std::process::exit(rc);
    }

    // Bootstrap env overrides from hako.toml / nyash.toml [env] early (管理棟)
    env_config::bootstrap_from_toml_env();
    maybe_pin_program_json_from_file_env();
    maybe_pin_phase0_program_json_builder_env();
    // Reject explicitly enabled options for the retired Rust selfhost route.
    for key in [
        "NYASH_USE_NY_COMPILER",
        "NYASH_USE_NY_COMPILER_EXE",
        "NYASH_NY_COMPILER_USE_PY",
        "NYASH_SELFHOST_INLINE_FORCE",
    ] {
        if hakorune_runtime::config::env::env_bool(key) {
            clap::Error::raw(
                clap::error::ErrorKind::UnknownArgument,
                format!("unexpected environment option '{key}' found\n"),
            )
            .exit();
        }
    }
    // Parse command-line arguments
    let config = CliConfig::parse();
    // Ensure Ring0 before any deprecation logging path that may call get_global_ring0().
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    if invoked_as_legacy_nyash() {
        let ring0 = hakorune_runtime::runtime::get_global_ring0();
        ring0
            .log
            .warn("[deprecate] 'nyash' binary is deprecated. Please use 'hakorune'.");
        let allow_legacy = hakorune_runtime::config::env::env_string("HAKO_ALLOW_NYASH").as_deref() == Some("1")
            || hakorune_runtime::config::env::env_string("NYASH_ALLOW_NYASH").as_deref() == Some("1");
        if !allow_legacy {
            std::process::exit(2);
        }
    }
    if let Some(exit_code) = nyash_rust::cli::maybe_reject_allocator_diagnostic_conflicts(&config) {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_reject_grammar_profile_legacy_env_conflict(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) = nyash_rust::cli::maybe_run_allocator_provider_combined_dry_run(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) = nyash_rust::cli::maybe_run_allocator_hook_dry_run(&config) {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_activation_safety_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_activation_decision_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_registry_snapshot_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_selection_decision_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_proof_bundle_consumption_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_allocator_provider_manifest_diagnostic(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) = nyash_rust::cli::maybe_run_provider_package_existing_binary(&config) {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) =
        nyash_rust::cli::maybe_run_provider_package_selected_binary_build(&config)
    {
        std::process::exit(exit_code);
    }
    if let Some(exit_code) = nyash_rust::cli::maybe_run_provider_package_hako_derived_build(&config)
    {
        std::process::exit(exit_code);
    }
    // Create and run the execution coordinator
    let runner = NyashRunner::new(config);
    runner.run();
}

#[cfg(test)]
mod tests {

    use hakorune_runtime::box_trait::{NyashBox, StringBox};

    #[test]
    fn test_main_functionality() {
        // Smoke: library module path wiring works
        let string_box = StringBox::new("test".to_string());
        assert_eq!(string_box.to_string_box().value, "test");
        let _ = (); // CLI wiring exists via nyash_rust::cli
    }
}
