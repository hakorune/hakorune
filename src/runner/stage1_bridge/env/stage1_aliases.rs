/*!
 * Phase-1 compatibility bridge child env - phase-1 alias propagation section.
 *
 * Mirrors the unified `NYASH_STAGE1_*` contract for child processes while
 * keeping legacy alias handling out of the facade.
 */

use super::Stage1ChildEnvConfig;
use crate::config::env::stage1;
use std::process::Command;

pub(super) fn apply(cmd: &mut Command, config: &Stage1ChildEnvConfig<'_>) {
    cmd.env("NYASH_STAGE1_CLI_CHILD", "1");

    if crate::config::env::nyash_stage1_mode_env().is_err() {
        if let Some(mode) = stage1::mode() {
            cmd.env("NYASH_STAGE1_MODE", mode);
        }
    }

    if crate::config::env::nyash_stage1_input_env().is_err() {
        if let Some(src) = stage1::input_path() {
            cmd.env("NYASH_STAGE1_INPUT", src);
        }
    }

    if crate::config::env::nyash_stage1_backend_env().is_err() {
        if let Some(backend) = config.backend_hint {
            cmd.env("NYASH_STAGE1_BACKEND", backend);
        }
    }

    if crate::config::env::nyash_stage1_program_json_env().is_err() {
        if let Some(program_json) = stage1::program_json_path() {
            cmd.env("NYASH_STAGE1_PROGRAM_JSON", program_json);
        }
    }

    if crate::config::env::stage1_cli_entry_env().is_err() {
        if let Some(entry_path) = config.entry_path {
            cmd.env("STAGE1_CLI_ENTRY", entry_path);
        }
    }

    if crate::config::env::hakorune_stage1_entry_env().is_err() {
        if let Some(entry_path) = config.entry_path {
            cmd.env("HAKORUNE_STAGE1_ENTRY", entry_path);
        }
    }

    if crate::config::env::entry_env().is_err() {
        cmd.env("NYASH_ENTRY", config.entry_fn);
    }

    if crate::config::env::stage1_backend_env().is_err() {
        if let Some(backend) = config.backend_hint {
            cmd.env("STAGE1_BACKEND", backend);
        }
    }
}
