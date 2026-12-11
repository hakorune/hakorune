//! Parser-related environment flags
//!
//! This module groups all parser and language feature flags.
//! Use this for IDE autocomplete to discover parser flags easily.

use hakorune_runtime::config::env::{env_flag, warn_alias_once};

pub fn parser_features_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_FEATURES")
}

fn nyash_features_list() -> Option<Vec<String>> {
    let raw = parser_features_env().ok()?;
    let list: Vec<String> = raw
        .split(',')
        .filter_map(|s| {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_ascii_lowercase())
            }
        })
        .collect();
    if list.is_empty() {
        None
    } else {
        Some(list)
    }
}

fn feature_stage3_enabled() -> bool {
    feature_enabled(["stage3", "parserstage3"])
}

fn feature_enabled<const N: usize>(targets: [&str; N]) -> bool {
    if let Some(list) = nyash_features_list() {
        for item in list {
            let normalized = item.replace(['-', '_'], "");
            for target in targets.iter() {
                if normalized == *target {
                    return true;
                }
            }
        }
    }
    false
}

/// Parser gate for optimization annotations.
///
/// Enabled when NYASH_FEATURES includes one of:
/// - opt-annotations
/// - opt_annotations
/// - optannotations
///
/// Default: OFF.
pub fn parser_opt_annotations_enabled() -> bool {
    feature_enabled(["optannotations"])
}

/// Parser gate for Rune v0 contract annotations.
///
/// Rune declaration metadata is standard parser surface.
///
/// `NYASH_FEATURES=rune` remains a compatibility no-op for older scripts that
/// still spell the rollout gate explicitly.
pub fn parser_rune_enabled() -> bool {
    true
}

pub fn nyash_parser_stage3_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_PARSER_STAGE3")
}

pub fn hako_parser_stage3_env() -> Result<String, std::env::VarError> {
    std::env::var("HAKO_PARSER_STAGE3")
}

/// Core (Rust) parser syntax-3 gate (default ON).
/// Precedence:
/// 1) NYASH_FEATURES contains compatibility tokens `stage3`/`parser-stage3`
/// 2) Legacy env aliases (NYASH_PARSER_STAGE3 / HAKO_PARSER_STAGE3)
/// 3) Default true (syntax-3 is standard syntax)
pub fn parser_stage3_enabled() -> bool {
    if feature_stage3_enabled() {
        return true;
    }
    if let Some(v) = nyash_parser_stage3_env()
        .ok()
        .as_deref()
        .map(hakorune_runtime::config::env::env_value_is_enabled)
    {
        warn_alias_once("NYASH_PARSER_STAGE3", "NYASH_FEATURES=stage3");
        return v;
    }
    if let Some(v) = hako_parser_stage3_env()
        .ok()
        .as_deref()
        .map(hakorune_runtime::config::env::env_value_is_enabled)
    {
        warn_alias_once("HAKO_PARSER_STAGE3", "NYASH_FEATURES=stage3");
        return v;
    }
    true
}

pub fn block_catch_enabled() -> bool {
    std::env::var("NYASH_BLOCK_CATCH").as_deref() == Ok("1") || parser_stage3_enabled()
}

pub fn method_catch_enabled() -> bool {
    std::env::var("NYASH_METHOD_CATCH").as_deref() == Ok("1") || parser_stage3_enabled()
}

/// Parser gate for Unified Members (stored/computed/once/birth_once).
/// Default: ON during Phase-15 (set NYASH_ENABLE_UNIFIED_MEMBERS=0|false|off to disable).
pub fn unified_members() -> bool {
    match std::env::var("NYASH_ENABLE_UNIFIED_MEMBERS").ok() {
        Some(v) => {
            let lv = v.to_ascii_lowercase();
            !(lv == "0" || lv == "false" || lv == "off")
        }
        None => true,
    }
}

/// Entry policy: allow top-level `main` resolution in addition to `Main.main`.
/// Default: true (prefer `Main.main` when both exist; otherwise accept `main`).
pub fn entry_allow_toplevel_main() -> bool {
    match std::env::var("NYASH_ENTRY_ALLOW_TOPLEVEL_MAIN").ok() {
        Some(v) => {
            let v = v.to_ascii_lowercase();
            v == "1" || v == "true" || v == "on"
        }
        None => true,
    }
}

pub fn scopebox_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_SCOPEBOX_ENABLE")
}

/// Static box parser trace gate (NYASH_PARSER_TRACE_STATIC=1).
pub fn parser_static_trace_enabled() -> bool {
    env_flag("NYASH_PARSER_TRACE_STATIC").unwrap_or(false)
}

/// Compat seam gate for bare `=` at static box member level.
pub fn parser_static_seam_tolerant_enabled() -> bool {
    env_flag("NYASH_PARSER_SEAM_TOLERANT").unwrap_or(false)
}
