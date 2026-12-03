/*!
 * Phase-1 compatibility bridge child env - runtime defaults section.
 *
 * Keeps bridge-local runtime defaults and mainline MIR builder locks out of the
 * top-level child-env facade.
 */

use std::process::Command;

pub(super) fn apply(cmd: &mut Command) {
    if !crate::config::env::stage1::nyrt_silent_result_present() {
        cmd.env("NYASH_NYRT_SILENT_RESULT", "1");
    }
    if crate::config::env::disable_plugins_env().is_err() {
        cmd.env("NYASH_DISABLE_PLUGINS", "0");
    }
    if crate::config::env::filebox_mode_env().is_err() {
        cmd.env("NYASH_FILEBOX_MODE", "auto");
    }
    if crate::config::env::box_factory_policy_env().is_err() {
        cmd.env("NYASH_BOX_FACTORY_POLICY", "builtin_first");
    }
    cmd.env("HAKO_MIR_BUILDER_METHODIZE", "1");
    cmd.env("NYASH_MIR_UNIFIED_CALL", "1");

    // Mainline lock: keep MirBuilder on internal-only route.
    // Delegate route (env.mirbuilder.emit) is treated as compatibility-only.
    cmd.env("HAKO_SELFHOST_NO_DELEGATE", "1");
    cmd.env("HAKO_MIR_BUILDER_DELEGATE", "0");
}
