//! Phase 191: LoopForm Utilities
//!
//! LoopForm debug logging control.

/// Phase 27.4C Cleanup: Check if LoopForm debug logging is enabled
///
/// Returns true if the `NYASH_LOOPFORM_DEBUG` environment variable is set.
/// This helper avoids duplicate checks across multiple locations.
#[inline]
pub fn is_loopform_debug_enabled() -> bool {
    std::env::var("NYASH_LOOPFORM_DEBUG").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_loopform_debug_enabled() {
        // Should return false if env var not set (default case)
        // Note: Actual value depends on environment, so we just check it compiles
        let _ = is_loopform_debug_enabled();
    }
}
