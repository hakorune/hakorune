//! Environment policy shared by the runtime and its callers.

pub mod dump;
// Phase 124: hako_check module removed (JoinIR-only consolidation)
// pub mod hako_check;
pub mod joinir_dev;
pub mod nyrt;

// New modular organization
mod box_factory_flags;
mod builder_flags;
mod helper_boundary_flags;
mod llvm_provider_flags;
mod mir_flags;
mod paths;
mod runner_flags;
mod string_flags;
mod verification_flags;
mod vm_backend_flags;

pub use dump::*;
// Phase 124: hako_check exports removed (JoinIR-only consolidation)
// pub use hako_check::*;
pub use joinir_dev::*;
pub use nyrt::*;

// Backward-compatible re-exports (NO BREAKING CHANGES!)
pub use box_factory_flags::*;
pub use builder_flags::*;
pub use helper_boundary_flags::*;
pub use llvm_provider_flags::*;
pub use mir_flags::*;
pub use paths::*;
pub use runner_flags::*;
pub use string_flags::*;
pub use verification_flags::*;
pub use vm_backend_flags::*;


use once_cell::sync::OnceCell;
use std::collections::HashSet;
use std::sync::Mutex;

static WARNED_ALIASES: OnceCell<Mutex<HashSet<String>>> = OnceCell::new();

/// Generic boolean env parser: accepts 1/true/on (case-insensitive) as true.
pub fn env_bool(key: &str) -> bool {
    env_flag(key).unwrap_or(false)
}

/// Generic boolean env parser with default when unset.
pub fn env_bool_default(key: &str, default: bool) -> bool {
    env_flag(key).unwrap_or(default)
}

pub fn env_flag(var: &str) -> Option<bool> {
    std::env::var(var).ok().as_deref().map(env_value_is_enabled)
}

#[doc(hidden)]
pub fn env_value_is_enabled(value: &str) -> bool {
    value == "1" || value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("on")
}

/// Boolean env parser with a deprecated alias.
///
/// Use this for new Hakorune/Hako-primary env vars that keep a `NYASH_*`
/// compatibility spelling. The primary key always wins when both are set.
pub fn env_bool_with_alias(primary: &str, alias: &str) -> bool {
    if let Some(value) = env_flag(primary) {
        return value;
    }
    if let Some(value) = env_flag(alias) {
        warn_alias_once(alias, primary);
        return value;
    }
    false
}

/// Boolean env parser with a deprecated alias and default when both are unset.
pub fn env_bool_default_with_alias(primary: &str, alias: &str, default: bool) -> bool {
    if let Some(value) = env_flag(primary) {
        return value;
    }
    if let Some(value) = env_flag(alias) {
        warn_alias_once(alias, primary);
        return value;
    }
    default
}

/// Generic env presence check: returns true when the key is set (any value).
pub fn env_present(key: &str) -> bool {
    std::env::var(key).is_ok()
}

/// Generic env presence check with a deprecated alias.
pub fn env_present_with_alias(primary: &str, alias: &str) -> bool {
    if std::env::var(primary).is_ok() {
        return true;
    }
    if std::env::var(alias).is_ok() {
        warn_alias_once(alias, primary);
        return true;
    }
    false
}

#[doc(hidden)]
pub fn unicode_env_value(
    value: Option<std::ffi::OsString>,
) -> Result<String, std::env::VarError> {
    value
        .ok_or(std::env::VarError::NotPresent)?
        .into_string()
        .map_err(std::env::VarError::NotUnicode)
}

/// Generic env string fetch.
pub fn env_string(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// Generic env string fetch with a deprecated alias.
///
/// The primary key wins when both are set.
pub fn env_string_with_alias(primary: &str, alias: &str) -> Option<String> {
    if let Ok(value) = std::env::var(primary) {
        return Some(value);
    }
    if let Ok(value) = std::env::var(alias) {
        warn_alias_once(alias, primary);
        return Some(value);
    }
    None
}

fn trim_env_value(value: String) -> Option<String> {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Trimmed env string fetch with a deprecated alias.
///
/// Empty or whitespace-only values are treated as unset. The primary key wins
/// when it has a non-empty value; otherwise the alias is checked.
pub fn env_string_trimmed_with_alias(primary: &str, alias: &str) -> Option<String> {
    if let Ok(value) = std::env::var(primary) {
        if let Some(value) = trim_env_value(value) {
            return Some(value);
        }
    }
    if let Ok(value) = std::env::var(alias) {
        if let Some(value) = trim_env_value(value) {
            warn_alias_once(alias, primary);
            return Some(value);
        }
    }
    None
}

pub fn warn_alias_once(alias: &str, primary: &str) {
    let set = WARNED_ALIASES.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut s) = set.lock() {
        if !s.contains(alias) {
            // Env alias warnings can fire during early CLI parsing, before main() has
            // explicitly initialized Ring0. Keep the warning path fail-fast but
            // self-contained by ensuring Ring0 on first use.
            let ring0 = crate::runtime::ring0::ensure_global_ring0_initialized();
            ring0.log.warn(&format!(
                "[deprecate/env] '{}' is deprecated; use '{}'",
                alias, primary
            ));
            s.insert(alias.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_alias_helpers_bool_prefers_primary() {
        crate::test_support::with_env_vars(
            &[
                ("HAKORUNE_TEST_BOOL", Some("0")),
                ("NYASH_TEST_BOOL", Some("1")),
            ],
            || {
                assert!(!env_bool_with_alias(
                    "HAKORUNE_TEST_BOOL",
                    "NYASH_TEST_BOOL"
                ));
            },
        );
    }

    #[test]
    fn env_alias_helpers_string_prefers_primary() {
        crate::test_support::with_env_vars(
            &[
                ("HAKORUNE_TEST_STRING", Some("primary")),
                ("NYASH_TEST_STRING", Some("alias")),
            ],
            || {
                assert_eq!(
                    env_string_with_alias("HAKORUNE_TEST_STRING", "NYASH_TEST_STRING"),
                    Some("primary".to_string())
                );
            },
        );
    }

    #[test]
    fn env_alias_helpers_read_legacy_when_primary_absent() {
        crate::test_support::with_env_vars(
            &[
                ("HAKORUNE_TEST_ALIAS_ONLY", None),
                ("NYASH_TEST_ALIAS_ONLY", Some("on")),
            ],
            || {
                assert!(env_bool_with_alias(
                    "HAKORUNE_TEST_ALIAS_ONLY",
                    "NYASH_TEST_ALIAS_ONLY"
                ));
                assert!(env_present_with_alias(
                    "HAKORUNE_TEST_ALIAS_ONLY",
                    "NYASH_TEST_ALIAS_ONLY"
                ));
                assert_eq!(
                    env_string_with_alias("HAKORUNE_TEST_ALIAS_ONLY", "NYASH_TEST_ALIAS_ONLY"),
                    Some("on".to_string())
                );
            },
        );
    }

    #[test]
    fn env_alias_helpers_trimmed_string_falls_back_on_empty_primary() {
        crate::test_support::with_env_vars(
            &[
                ("HAKORUNE_TEST_TRIMMED", Some("   ")),
                ("NYASH_TEST_TRIMMED", Some("  alias/path  ")),
            ],
            || {
                assert_eq!(
                    env_string_trimmed_with_alias("HAKORUNE_TEST_TRIMMED", "NYASH_TEST_TRIMMED"),
                    Some("alias/path".to_string())
                );
            },
        );
    }
}
