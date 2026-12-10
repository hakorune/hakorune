//! Selfhost compiler-related environment flags
//!
//! This module groups all selfhost NY compiler flags.
//! Use this for IDE autocomplete to discover selfhost compiler flags easily.

// Self-host compiler knobs
pub fn ny_compiler_timeout_ms() -> u64 {
    std::env::var("NYASH_NY_COMPILER_TIMEOUT_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2000)
}

/// Optional timeout override for Stage-1 emit routes (`--hako-emit-mir-json` / emit-program).
///
/// Falls back to `NYASH_NY_COMPILER_TIMEOUT_MS` when unset.
pub fn ny_compiler_emit_timeout_ms() -> u64 {
    std::env::var("NYASH_STAGE1_EMIT_TIMEOUT_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(ny_compiler_timeout_ms)
}
