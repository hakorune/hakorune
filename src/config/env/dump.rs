//! Dump / diagnostics env helpers.

pub use hakorune_runtime::config::env::dump::*;

/// Optional dump path for MIR printer output (JSON v0 route only).
pub fn rust_mir_dump_path() -> Option<String> {
    std::env::var("RUST_MIR_DUMP_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
