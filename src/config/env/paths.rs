//! Path resolution helpers (SSOT for env-derived paths).

use super::{env_string_trimmed_with_alias, warn_alias_once};

pub use hakorune_runtime::config::env::{nyrt_entry_exe_dir, nyrt_entry_current_dir_display, nyrt_entry_apply_windows_path_shaping, hako_root};

fn env_string_trimmed(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Compatibility wrapper for existing callers.
pub fn nyash_root() -> Option<String> {
    hako_root()
}

/// Ensure both preferred and compatibility root variables are visible to child
/// tooling. Used by dev-mode CLI setup after the user explicitly opted in.
pub fn ensure_root_aliases_from_cwd() {
    let hako_root = env_string_trimmed("HAKO_ROOT");
    let nyash_root = env_string_trimmed("NYASH_ROOT");
    match (hako_root, nyash_root) {
        (None, None) => {
            if let Ok(cwd) = std::env::current_dir() {
                let root = cwd.display().to_string();
                std::env::set_var("HAKO_ROOT", &root);
                std::env::set_var("NYASH_ROOT", root);
            }
        }
        (None, Some(root)) => {
            warn_alias_once("NYASH_ROOT", "HAKO_ROOT");
            std::env::set_var("HAKO_ROOT", root);
        }
        (Some(root), None) => {
            std::env::set_var("NYASH_ROOT", root);
        }
        (Some(_), Some(_)) => {}
    }
}

/// Hakorune executable path hint.
///
/// `HAKO_BIN` is the preferred spelling. `NYASH_BIN` remains a compatibility
/// alias while callers migrate.
pub fn hako_bin() -> Option<String> {
    env_string_trimmed_with_alias("HAKO_BIN", "NYASH_BIN")
}

/// Compatibility wrapper for existing callers.
pub fn nyash_bin() -> Option<String> {
    hako_bin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_path_helpers_have_current_process_context() {
        assert!(nyrt_entry_exe_dir().is_some());
        assert!(nyrt_entry_current_dir_display().is_some());
    }

    #[test]
    fn hako_root_prefers_primary_and_trims_value() {
        crate::test_support::with_env_vars(
            &[
                ("HAKO_ROOT", Some("  /tmp/hakorune-root  ")),
                ("NYASH_ROOT", Some("/tmp/legacy-root")),
            ],
            || {
                assert_eq!(hako_root(), Some("/tmp/hakorune-root".to_string()));
                assert_eq!(nyash_root(), Some("/tmp/hakorune-root".to_string()));
            },
        );
    }

    #[test]
    fn hako_root_uses_legacy_alias_when_primary_empty() {
        crate::test_support::with_env_vars(
            &[
                ("HAKO_ROOT", Some("   ")),
                ("NYASH_ROOT", Some(" /tmp/legacy-root ")),
            ],
            || {
                assert_eq!(hako_root(), Some("/tmp/legacy-root".to_string()));
            },
        );
    }

    #[test]
    fn hako_bin_prefers_primary_and_keeps_legacy_wrapper() {
        crate::test_support::with_env_vars(
            &[
                ("HAKO_BIN", Some(" target/release/hakorune ")),
                ("NYASH_BIN", Some("target/release/nyash")),
            ],
            || {
                assert_eq!(hako_bin(), Some("target/release/hakorune".to_string()));
                assert_eq!(nyash_bin(), Some("target/release/hakorune".to_string()));
            },
        );
    }
}
