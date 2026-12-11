/*!
 * Phase-1 compatibility bridge emit output-path helper.
 *
 * Centralizes bridge-local output-path resolution for stub emit and binary-only
 * direct emit routes.
 */

pub(super) fn resolve_mir_out_path(cli_path: Option<String>) -> Option<String> {
    cli_path
        .or_else(|| std::env::var("NYASH_STAGE1_EMIT_MIR_OUT").ok())
        .or_else(|| std::env::var("HAKO_STAGE1_EMIT_MIR_OUT").ok())
}

#[cfg(test)]
mod tests {
    use super::resolve_mir_out_path;
    use hakorune_runtime::test_support::ScopedTestConfig;

    #[test]
    fn resolve_mir_out_path_prefers_cli_over_env() {
        let _env = ScopedTestConfig::apply(&[
            ("NYASH_STAGE1_EMIT_MIR_OUT", Some("env-primary.json")),
            ("HAKO_STAGE1_EMIT_MIR_OUT", Some("env-legacy.json")),
        ]);

        assert_eq!(
            resolve_mir_out_path(Some("cli.json".to_string())),
            Some("cli.json".to_string())
        );
    }

    #[test]
    fn resolve_mir_out_path_falls_back_to_legacy_env_alias() {
        let _env = ScopedTestConfig::apply(&[("HAKO_STAGE1_EMIT_MIR_OUT", Some("legacy.json"))]);

        assert_eq!(resolve_mir_out_path(None), Some("legacy.json".to_string()));
    }
}
