//! Select storage for String substring results.

use std::sync::OnceLock;

#[inline(always)]
pub(crate) fn substring_view_enabled() -> bool {
    static SUBSTRING_VIEW_ENABLED: OnceLock<bool> = OnceLock::new();
    crate::env_flags::flag_default_on_cached(&SUBSTRING_VIEW_ENABLED, "NYASH_LLVM_FAST")
}
