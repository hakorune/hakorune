/*!
 * Phase-1 compatibility bridge entry guard helper.
 *
 * Owns child-recursion guard, top-level enablement guard, and bridge-entry
 * trace/debug logging so `mod.rs` stays focused on dispatch.
 */

use crate::config::env::stage1;

pub(super) fn should_engage() -> bool {
    if hakorune_runtime::config::env::cli_verbose_level() == 2 {
        let ring0 = hakorune_runtime::runtime::get_global_ring0();
        ring0.log.debug(&format!(
            "[stage1-bridge/trace] maybe_run_stage1_cli_stub invoked"
        ));
    }

    if stage1::child_invocation() {
        if hakorune_runtime::config::env::cli_verbose_level() == 2 {
            let ring0 = hakorune_runtime::runtime::get_global_ring0();
            ring0.log.debug(&format!(
                "[stage1-bridge/trace] skip: NYASH_STAGE1_CLI_CHILD=1"
            ));
        }
        return false;
    }

    if !stage1::enabled() {
        if hakorune_runtime::config::env::cli_verbose_level() == 2 {
            let ring0 = hakorune_runtime::runtime::get_global_ring0();
            ring0.log.debug(&format!(
                "[stage1-bridge/trace] skip: NYASH_USE_STAGE1_CLI!=1"
            ));
        }
        return false;
    }

    if hakorune_runtime::config::env::cli_verbose() || hakorune_runtime::config::env::cli_verbose_level() == 2 {
        let ring0 = hakorune_runtime::runtime::get_global_ring0();
        ring0.log.debug(&format!(
            "[stage1-bridge/debug] NYASH_USE_STAGE1_CLI=1 detected"
        ));
    }

    true
}

#[cfg(test)]
mod tests {
    use super::should_engage;
    use hakorune_runtime::test_support::ScopedTestConfig;

    #[test]
    fn should_engage_returns_false_for_child_invocation() {
        let _env = ScopedTestConfig::apply(&[
            ("NYASH_USE_STAGE1_CLI", Some("1")),
            ("NYASH_STAGE1_CLI_CHILD", Some("1")),
        ]);

        assert!(!should_engage());
    }

    #[test]
    fn should_engage_returns_false_when_bridge_disabled() {
        let _env = ScopedTestConfig::apply(&[
            ("NYASH_USE_STAGE1_CLI", None),
            ("HAKO_STAGE1_ENABLE", None),
            ("HAKO_EMIT_PROGRAM_JSON", None),
            ("HAKO_EMIT_MIR_JSON", None),
            ("NYASH_STAGE1_CLI_CHILD", None),
        ]);

        assert!(!should_engage());
    }

    #[test]
    fn should_engage_returns_true_for_enabled_non_child_lane() {
        let _env = ScopedTestConfig::apply(&[
            ("NYASH_USE_STAGE1_CLI", Some("1")),
            ("NYASH_STAGE1_CLI_CHILD", None),
        ]);

        assert!(should_engage());
    }
}
