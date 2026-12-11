/*!
 * child_env.rs — Runner helper utilities (OOB strict, quiet exit policies)
 */

pub fn pre_run_reset_oob_if_strict() {
    if crate::config::env::oob_strict_fail() {
        hakorune_runtime::runtime::observe::reset();
    }
}

/// Apply a consistent child environment for selfhost/core wrapper executions.
/// - Forces JSON-only quiet pipe
/// - Disables plugins to avoid host-side side effects
/// - Disables file-based using resolution (namespace-first policy)
/// - Skips nyash.toml env injection to reduce drift
/// - Propagates Stage-3 parser flags to ensure 'local' keyword support in nested compilations
pub fn apply_core_wrapper_env(cmd: &mut std::process::Command) {
    // Remove noisy or recursive toggles
    cmd.env_remove("NYASH_USE_NY_COMPILER");
    cmd.env_remove("NYASH_CLI_VERBOSE");
    // Enforce quiet JSON capture (allow override for debug)
    if hakorune_runtime::config::env::json_only_flag().is_none() {
        cmd.env("NYASH_JSON_ONLY", "1");
    }
    // Restrict environment to avoid plugin/using drift
    cmd.env("NYASH_DISABLE_PLUGINS", "1");
    cmd.env("NYASH_SKIP_TOML_ENV", "1");
    cmd.env("NYASH_USING_AST", "0");
    cmd.env("NYASH_ALLOW_USING_FILE", "0");
    cmd.env("HAKO_ALLOW_USING_FILE", "0");

    // Phase 25.1b fix: Propagate Stage-3 parser flags to child processes
    // When selfhost builder uses `using` to load modules, the inline compiler
    // needs Stage-3 support for `local` keyword. Without this, we get:
    // "Undefined variable: local" in nested compilation.
    // Preferred propagation: NYASH_FEATURES carries Stage-3 (legacy envs kept for compatibility)
    if let Ok(val) = crate::config::env::parser_features_env() {
        cmd.env("NYASH_FEATURES", val);
    } else if crate::config::env::parser_stage3_enabled() {
        cmd.env("NYASH_FEATURES", "stage3");
    }
    if let Ok(val) = crate::config::env::nyash_parser_stage3_env() {
        cmd.env("NYASH_PARSER_STAGE3", val);
    }
    if let Ok(val) = crate::config::env::hako_parser_stage3_env() {
        cmd.env("HAKO_PARSER_STAGE3", val);
    }
    if let Ok(val) = crate::config::env::parser_semicolon_env() {
        cmd.env("NYASH_PARSER_ALLOW_SEMICOLON", val);
    }
}
