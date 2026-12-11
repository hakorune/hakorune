//! Verification and checking-related environment flags
//!
//! This module groups all verification, checking, and testing flags.
//! Use this for IDE autocomplete to discover verification flags easily.

use super::env_bool_default;

/// Global fail-fast policy for runtime fallbacks.
/// Default: ON (true) to prohibit silent/different-route fallbacks in Rust layer.
/// Set NYASH_FAIL_FAST=0 to temporarily allow legacy fallbacks during bring-up.
pub fn fail_fast() -> bool {
    env_bool_default("NYASH_FAIL_FAST", true)
}

/// Runner/CLI common toggles (hot-path centralization)
pub fn cli_verbose() -> bool {
    // Use cli_verbose_level from dump module
    super::dump::cli_verbose_level() > 0
}
