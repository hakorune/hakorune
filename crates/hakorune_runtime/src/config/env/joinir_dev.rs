//! JoinIR development / experimental flags (SSOT).
//! Phase 72-C: Consolidate all NYASH_JOINIR_* dev flags through centralized helpers.

use super::env_bool;

pub(crate) fn strict_alias_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_JOINIR_STRICT")
}

/// HAKO_JOINIR_STRICT=1 or NYASH_JOINIR_STRICT=1 - Strict validation mode
///
/// Phase 138-P2-A: Supports both HAKO_ and NYASH_ prefixes for compatibility
pub fn strict_enabled() -> bool {
    strict_alias_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
        || env_bool("NYASH_JOINIR_STRICT")
}
