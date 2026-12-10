/*!
 * Phase-1 compatibility CLI bridge - child environment facade
 *
 * Keeps one child-env entrypoint for the bridge while delegating each policy
 * section to a focused helper module:
 * - runtime defaults
 * - phase-1 compatibility alias propagation
 * - parser / phase-1 using toggles and mode-B compatibility aliases
 */

mod parser_stageb;
mod runtime_defaults;
mod stage1_aliases;

use super::modules::Stage1ModuleEnvLists;
use std::process::Command;

pub(super) struct Stage1ChildEnvConfig<'a> {
    pub(super) entry_path: Option<&'a str>,
    pub(super) entry_fn: &'a str,
    pub(super) backend_hint: Option<&'a str>,
    pub(super) module_env_lists: Stage1ModuleEnvLists,
}

/// Configure environment variables for the phase-1 CLI child process.
///
/// Child env policy stays split by responsibility so callers keep a single
/// bridge-local entrypoint without reintroducing mixed mode/backend parsing.
pub(super) fn configure_stage1_env(cmd: &mut Command, config: Stage1ChildEnvConfig<'_>) {
    stage1_aliases::apply(cmd, &config);
    runtime_defaults::apply(cmd);
    parser_stageb::apply(cmd, &config);
}

#[cfg(test)]
mod tests {
    use super::{configure_stage1_env, Stage1ChildEnvConfig};
    use crate::runner::stage1_bridge::modules::Stage1ModuleEnvLists;
    use crate::test_support::ScopedTestConfig;
    use std::collections::BTreeMap;
    use std::process::Command;

    fn command_env_map(cmd: &Command) -> BTreeMap<String, String> {
        cmd.get_envs()
            .filter_map(|(key, value)| {
                Some((
                    key.to_string_lossy().into_owned(),
                    value?.to_string_lossy().into_owned(),
                ))
            })
            .collect()
    }

    fn configure_fixture(config: Stage1ChildEnvConfig<'_>) -> BTreeMap<String, String> {
        let mut cmd = Command::new("true");
        configure_stage1_env(&mut cmd, config);
        command_env_map(&cmd)
    }

    #[test]
    fn configure_stage1_env_keeps_parent_backend_aliases_out_of_child_env() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_STAGE1_MODE", None),
            ("NYASH_STAGE1_MODE", None),
            ("HAKO_EMIT_PROGRAM_JSON", None),
            ("HAKO_STAGE1_INPUT", None),
            ("NYASH_STAGE1_INPUT", None),
            ("STAGE1_INPUT", None),
            ("HAKO_STAGE1_PROGRAM_JSON", None),
            ("NYASH_STAGE1_PROGRAM_JSON", None),
            ("HAKO_STAGE1_BACKEND", None),
            ("NYASH_STAGE1_BACKEND", None),
            ("NYASH_ENTRY", None),
            ("STAGE1_EMIT_PROGRAM_JSON", Some("1")),
            ("STAGE1_SOURCE", Some("fixtures/demo.hako")),
            ("STAGE1_PROGRAM_JSON", Some("target/demo.program.json")),
            ("STAGE1_BACKEND", Some("llvm")),
        ]);

        let envs = configure_fixture(Stage1ChildEnvConfig {
            entry_path: Some("lang/src/runner/stage1_cli_env.hako"),
            entry_fn: "Main.main/0",
            backend_hint: None,
            module_env_lists: Stage1ModuleEnvLists::default(),
        });

        assert_eq!(envs.get("NYASH_STAGE1_CLI_CHILD"), Some(&"1".to_string()));
        assert_eq!(
            envs.get("NYASH_STAGE1_MODE"),
            Some(&"emit-program".to_string())
        );
        assert_eq!(
            envs.get("NYASH_STAGE1_INPUT"),
            Some(&"fixtures/demo.hako".to_string())
        );
        assert_eq!(
            envs.get("NYASH_STAGE1_PROGRAM_JSON"),
            Some(&"target/demo.program.json".to_string())
        );
        assert!(!envs.contains_key("NYASH_STAGE1_BACKEND"));
        assert!(!envs.contains_key("STAGE1_BACKEND"));
        assert_eq!(
            envs.get("STAGE1_CLI_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
        assert_eq!(
            envs.get("HAKORUNE_STAGE1_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
    }

    #[test]
    fn configure_stage1_env_sets_runtime_and_stageb_defaults() {
        let _clear = ScopedTestConfig::apply(&[
            ("NYASH_NYRT_SILENT_RESULT", None),
            ("NYASH_DISABLE_PLUGINS", None),
            ("NYASH_FILEBOX_MODE", None),
            ("NYASH_BOX_FACTORY_POLICY", None),
            ("HAKO_MIR_BUILDER_METHODIZE", None),
            ("NYASH_MIR_UNIFIED_CALL", None),
            ("HAKO_STAGE1_APPLY_USINGS", None),
            ("HAKO_STAGEB_APPLY_USINGS", None),
            ("NYASH_ENABLE_USING", None),
            ("HAKO_ENABLE_USING", None),
            ("NYASH_FEATURES", None),
            ("NYASH_PARSER_STAGE3", None),
            ("HAKO_PARSER_STAGE3", None),
            ("HAKO_STAGE1_MODULES_LIST", None),
            ("HAKO_STAGE1_MODULE_ROOTS_LIST", None),
            ("HAKO_STAGEB_MODULES_LIST", None),
            ("HAKO_STAGEB_MODULE_ROOTS_LIST", None),
            ("STAGE1_CLI_ENTRY", None),
            ("HAKORUNE_STAGE1_ENTRY", None),
            ("NYASH_ENTRY", None),
            ("STAGE1_BACKEND", None),
            ("HAKO_STAGE1_BACKEND", None),
            ("NYASH_STAGE1_BACKEND", None),
        ]);

        let envs = configure_fixture(Stage1ChildEnvConfig {
            entry_path: Some("lang/src/runner/stage1_cli_env.hako"),
            entry_fn: "Main.main/0",
            backend_hint: Some("vm"),
            module_env_lists: Stage1ModuleEnvLists {
                modules_list: Some("core=lang/core".into()),
                module_roots_list: Some("core=lang".into()),
            },
        });

        assert_eq!(envs.get("NYASH_NYRT_SILENT_RESULT"), Some(&"1".to_string()));
        assert_eq!(envs.get("NYASH_DISABLE_PLUGINS"), Some(&"0".to_string()));
        assert_eq!(envs.get("NYASH_FILEBOX_MODE"), Some(&"auto".to_string()));
        assert_eq!(
            envs.get("NYASH_BOX_FACTORY_POLICY"),
            Some(&"builtin_first".to_string())
        );
        assert_eq!(
            envs.get("HAKO_MIR_BUILDER_METHODIZE"),
            Some(&"1".to_string())
        );
        assert_eq!(envs.get("NYASH_MIR_UNIFIED_CALL"), Some(&"1".to_string()));
        assert_eq!(
            envs.get("HAKO_SELFHOST_NO_DELEGATE"),
            Some(&"1".to_string())
        );
        assert_eq!(
            envs.get("HAKO_MIR_BUILDER_DELEGATE"),
            Some(&"0".to_string())
        );
        assert_eq!(envs.get("HAKO_STAGE1_APPLY_USINGS"), Some(&"0".to_string()));
        assert_eq!(envs.get("HAKO_STAGEB_APPLY_USINGS"), Some(&"0".to_string()));
        assert_eq!(envs.get("NYASH_ENABLE_USING"), Some(&"1".to_string()));
        assert_eq!(envs.get("HAKO_ENABLE_USING"), Some(&"1".to_string()));
        assert_eq!(envs.get("NYASH_FEATURES"), Some(&"stage3".to_string()));
        assert_eq!(
            envs.get("HAKO_STAGE1_MODULES_LIST"),
            Some(&"core=lang/core".to_string())
        );
        assert_eq!(
            envs.get("HAKO_STAGEB_MODULES_LIST"),
            Some(&"core=lang/core".to_string())
        );
        assert_eq!(
            envs.get("HAKO_STAGE1_MODULE_ROOTS_LIST"),
            Some(&"core=lang".to_string())
        );
        assert_eq!(
            envs.get("HAKO_STAGEB_MODULE_ROOTS_LIST"),
            Some(&"core=lang".to_string())
        );
        assert_eq!(envs.get("NYASH_ENTRY"), Some(&"Main.main/0".to_string()));
        assert_eq!(
            envs.get("STAGE1_CLI_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
        assert_eq!(
            envs.get("HAKORUNE_STAGE1_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
        assert_eq!(envs.get("NYASH_STAGE1_BACKEND"), Some(&"vm".to_string()));
        assert_eq!(envs.get("STAGE1_BACKEND"), Some(&"vm".to_string()));
    }

    #[test]
    fn configure_stage1_env_preserves_parent_overrides_and_merges_stage3() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_STAGE1_APPLY_USINGS", None),
            ("STAGE1_CLI_ENTRY", None),
            ("HAKORUNE_STAGE1_ENTRY", None),
            ("NYASH_NYRT_SILENT_RESULT", Some("0")),
            ("HAKO_MIR_BUILDER_METHODIZE", Some("0")),
            ("NYASH_MIR_UNIFIED_CALL", Some("0")),
            ("HAKO_STAGEB_APPLY_USINGS", Some("1")),
            ("NYASH_ENABLE_USING", Some("0")),
            ("HAKO_ENABLE_USING", Some("0")),
            ("NYASH_FEATURES", Some("macro")),
            ("NYASH_ENTRY", Some("Custom.main/0")),
        ]);

        let envs = configure_fixture(Stage1ChildEnvConfig {
            entry_path: Some("lang/src/runner/stage1_cli_env.hako"),
            entry_fn: "Main.main/0",
            backend_hint: None,
            module_env_lists: Stage1ModuleEnvLists::default(),
        });

        assert!(!envs.contains_key("NYASH_NYRT_SILENT_RESULT"));
        assert_eq!(
            envs.get("HAKO_MIR_BUILDER_METHODIZE"),
            Some(&"1".to_string())
        );
        assert_eq!(envs.get("NYASH_MIR_UNIFIED_CALL"), Some(&"1".to_string()));
        assert_eq!(envs.get("HAKO_STAGE1_APPLY_USINGS"), Some(&"1".to_string()));
        assert!(!envs.contains_key("HAKO_STAGEB_APPLY_USINGS"));
        assert!(!envs.contains_key("NYASH_ENABLE_USING"));
        assert!(!envs.contains_key("HAKO_ENABLE_USING"));
        assert!(!envs.contains_key("NYASH_ENTRY"));
        assert_eq!(
            envs.get("STAGE1_CLI_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
        assert_eq!(
            envs.get("HAKORUNE_STAGE1_ENTRY"),
            Some(&"lang/src/runner/stage1_cli_env.hako".to_string())
        );
        assert_eq!(
            envs.get("NYASH_FEATURES"),
            Some(&"macro,stage3".to_string())
        );
    }
}
