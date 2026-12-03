//! Parser-related environment flags
//!
//! This module groups all parser and language feature flags.
//! Use this for IDE autocomplete to discover parser flags easily.

use super::{env_flag, warn_alias_once};

pub(crate) fn parser_features_env() -> Result<String, std::env::VarError> {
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

/// Unified parser gate for declaration metadata annotations during the compat window.
///
/// Canonical syntax is `@rune ...`, while `opt-annotations` remains a compat alias gate
/// until the legacy surface is retired.
pub fn parser_metadata_annotations_enabled() -> bool {
    parser_rune_enabled() || parser_opt_annotations_enabled()
}

pub(crate) fn nyash_parser_stage3_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_PARSER_STAGE3")
}

pub(crate) fn hako_parser_stage3_env() -> Result<String, std::env::VarError> {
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
        .map(super::env_value_is_enabled)
    {
        warn_alias_once("NYASH_PARSER_STAGE3", "NYASH_FEATURES=stage3");
        return v;
    }
    if let Some(v) = hako_parser_stage3_env()
        .ok()
        .as_deref()
        .map(super::env_value_is_enabled)
    {
        warn_alias_once("HAKO_PARSER_STAGE3", "NYASH_FEATURES=stage3");
        return v;
    }
    true
}

/// Parser compatibility gate for legacy `try` statement surface syntax.
///
/// Default: ON (compatibility preserved during migration).
/// Disable explicitly via `NYASH_FEATURES=no-try-compat` to enforce postfix
/// `catch/cleanup` only.
pub fn parser_try_compat_enabled() -> bool {
    if feature_enabled(["notrycompat"]) {
        return false;
    }
    true
}

/// Parser gate for Block‑Postfix Catch acceptance
/// Enabled when either NYASH_BLOCK_CATCH=1 or syntax-3 gate is on.
/// Phase 15.5 allows parsing a standalone `{ ... }` block optionally followed by
/// a single `catch (...) { ... }` and/or `finally { ... }`, which is folded into
/// ASTNode::TryCatch with the preceding block as the try body.
pub fn block_postfix_catch() -> bool {
    block_catch_enabled()
}

pub(crate) fn block_catch_enabled() -> bool {
    std::env::var("NYASH_BLOCK_CATCH").as_deref() == Ok("1") || parser_stage3_enabled()
}

/// Parser gate for method-level postfix catch/finally acceptance on method definitions.
/// Enabled when either NYASH_METHOD_CATCH=1 or syntax-3 gate is on.
pub fn method_catch() -> bool {
    method_catch_enabled()
}

pub(crate) fn method_catch_enabled() -> bool {
    std::env::var("NYASH_METHOD_CATCH").as_deref() == Ok("1") || parser_stage3_enabled()
}

/// Parser gate for expression-level postfix catch/cleanup acceptance.
/// Enabled when syntax-3 gate is on (NYASH_FEATURES=stage3 or legacy aliases). Separate gate can
/// be introduced in future if needed, but we keep minimal toggles now.
pub fn expr_postfix_catch() -> bool {
    parser_stage3_enabled()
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

/// Unicode decode toggle for string literals (\uXXXX, optional surrogate pairs).
/// Enabled when either HAKO_PARSER_DECODE_UNICODE=1 or NYASH_PARSER_DECODE_UNICODE=1.
/// Default: OFF (for strict backward compatibility).
pub fn parser_decode_unicode() -> bool {
    env_flag("HAKO_PARSER_DECODE_UNICODE")
        .or_else(|| env_flag("NYASH_PARSER_DECODE_UNICODE"))
        .unwrap_or(false)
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

/// Macro pre-expand mode for selfhost (NYASH_MACRO_SELFHOST_PRE_EXPAND).
/// Returns "1", "auto", or None.
pub fn macro_selfhost_pre_expand() -> Option<String> {
    std::env::var("NYASH_MACRO_SELFHOST_PRE_EXPAND").ok()
}

pub(crate) fn scopebox_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_SCOPEBOX_ENABLE")
}

/// ScopeBox enable flag (NYASH_SCOPEBOX_ENABLE=1).
pub fn scopebox_enable() -> bool {
    scopebox_env().ok().as_deref() == Some("1")
}

/// Static box parser trace gate (NYASH_PARSER_TRACE_STATIC=1).
pub fn parser_static_trace_enabled() -> bool {
    env_flag("NYASH_PARSER_TRACE_STATIC").unwrap_or(false)
}

/// Compat seam gate for a stray `static` token inside static box parsing.
pub fn parser_static_seam_break_on_static_enabled() -> bool {
    env_flag("NYASH_PARSER_SEAM_BREAK_ON_STATIC").unwrap_or(false)
}

/// Compat seam gate for bare `=` at static box member level.
pub fn parser_static_seam_tolerant_enabled() -> bool {
    env_flag("NYASH_PARSER_SEAM_TOLERANT").unwrap_or(false)
}

/// Strict static initializer gate.
pub fn parser_static_init_strict_enabled() -> bool {
    env_flag("NYASH_PARSER_STATIC_INIT_STRICT").unwrap_or(false)
}

pub(crate) fn parser_method_body_strict_env() -> Result<String, std::env::VarError> {
    std::env::var("NYASH_PARSER_METHOD_BODY_STRICT")
}

/// Strict static box method body gate.
pub fn parser_method_body_strict_enabled() -> bool {
    parser_method_body_strict_env()
        .ok()
        .as_deref()
        .is_some_and(super::env_value_is_enabled)
}
