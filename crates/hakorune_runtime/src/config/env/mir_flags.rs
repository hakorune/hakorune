//! Runtime garbage-collection and tracing settings.

use super::env_bool;
use std::sync::atomic::{AtomicU8, Ordering};

// ---- Phase 12: Nyash ABI (vtable) toggles ----
// ---- GC/Runtime tracing (execution-affecting visibility) ----
pub fn gc_trace_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_GC_TRACE")
}

pub fn gc_trace() -> bool {
    gc_trace_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}

pub fn runtime_checkpoint_trace() -> bool {
    env_bool("NYASH_RUNTIME_CHECKPOINT_TRACE")
}

pub fn gc_barrier_strict() -> bool {
    std::env::var("NYASH_GC_BARRIER_STRICT").ok().as_deref() == Some("1")
}

/// Return 0 (off) to 3 (max) for `NYASH_GC_TRACE`.
pub fn gc_trace_level() -> u8 {
    match gc_trace_env().ok().as_deref() {
        Some("1") => 1,
        Some("2") => 2,
        Some("3") => 3,
        Some(_) => 1,
        None => 0,
    }
}

const GC_MODE_CACHE_UNSET: u8 = u8::MAX;

static GC_MODE_CACHE: AtomicU8 = AtomicU8::new(GC_MODE_CACHE_UNSET);

fn encode_gc_mode(raw: &str) -> Option<u8> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "auto" | "rc+cycle" => Some(1),
        "off" => Some(2),
        _ => None,
    }
}

fn decode_gc_mode(code: u8) -> &'static str {
    match code {
        1 => "rc+cycle",
        2 => "off",
        _ => "rc+cycle",
    }
}

/// Return current GC mode string (auto default = "rc+cycle").
/// Allowed: "auto", "rc+cycle", "off"
pub fn gc_mode() -> String {
    let cached = GC_MODE_CACHE.load(Ordering::Relaxed);
    if cached != GC_MODE_CACHE_UNSET {
        return decode_gc_mode(cached).to_string();
    }

    match std::env::var("NYASH_GC_MODE").ok() {
        Some(m) if !m.trim().is_empty() => {
            if let Some(code) = encode_gc_mode(&m) {
                let _ = GC_MODE_CACHE.compare_exchange(
                    GC_MODE_CACHE_UNSET,
                    code,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                decode_gc_mode(code).to_string()
            } else {
                m
            }
        }
        _ => {
            let _ = GC_MODE_CACHE.compare_exchange(
                GC_MODE_CACHE_UNSET,
                1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
            "rc+cycle".to_string()
        }
    }
}

pub fn reset_gc_mode_cache() {
    GC_MODE_CACHE.store(GC_MODE_CACHE_UNSET, Ordering::Relaxed);
}

/// Typed GC mode getter (SSOT parser lives in runtime::gc_mode).
pub fn gc_mode_typed(
) -> Result<crate::runtime::gc_mode::GcMode, crate::runtime::gc_mode::GcModeParseError> {
    crate::runtime::gc_mode::GcMode::from_env_result()
}

/// Brief metrics emission (text)
pub fn gc_metrics() -> bool {
    std::env::var("NYASH_GC_METRICS").ok().as_deref() == Some("1")
}

/// Run a collection every N safepoints (if Some)
pub fn gc_collect_sp_interval() -> Option<u64> {
    std::env::var("NYASH_GC_COLLECT_SP").ok()?.parse().ok()
}

/// Run a collection when allocated bytes since last >= N (if Some)
pub fn gc_collect_alloc_bytes() -> Option<u64> {
    std::env::var("NYASH_GC_COLLECT_ALLOC").ok()?.parse().ok()
}
