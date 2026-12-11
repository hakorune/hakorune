//! Box Factory environment variable configuration
//!
//! Phase 286B: Consolidates NYASH_BOX_FACTORY_* and NYASH_PLUGIN_* flags
//! Direct environment access is kept in `src/config/env`; see
//! `docs/reference/environment-variables.md` for the durable contract.

pub fn box_introspect_trace_enabled() -> bool {
    std::env::var("NYASH_BOX_INTROSPECT_TRACE").as_deref() == Ok("1")
}
