//! Box Factory environment variable configuration
//!
//! Phase 286B: Consolidates NYASH_BOX_FACTORY_* and NYASH_PLUGIN_* flags
//! Direct environment access is kept in `src/config/env`; see
//! `docs/reference/environment-variables.md` for the durable contract.

pub use hakorune_runtime::config::env::{PluginExecMode, box_factory_policy_env, box_factory_policy, box_factory_policy_mode, set_box_factory_policy, reset_box_factory_policy, use_plugin_builtins_env, use_plugin_builtins, plugin_override_types_env, plugin_override_types, disable_plugins_env, filebox_mode_env, disable_plugins, debug_plugin_env, debug_plugin, dev_provider_trace, plugin_exec_mode};

pub fn box_introspect_trace_enabled() -> bool {
    std::env::var("NYASH_BOX_INTROSPECT_TRACE").as_deref() == Ok("1")
}
