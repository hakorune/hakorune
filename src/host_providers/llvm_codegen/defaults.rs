use std::path::PathBuf;

use super::Opts;

pub fn boundary_default_object_opts(
    out: Option<PathBuf>,
    nyrt: Option<PathBuf>,
    opt_level: Option<String>,
    timeout_ms: Option<u64>,
) -> Opts {
    Opts {
        out,
        nyrt,
        opt_level,
        timeout_ms,
        compile_recipe: Some("pure-first".to_string()),
        compat_replay: Some("none".to_string()),
    }
}

pub(super) fn physical_opt_level(opts: &Opts) -> Result<String, String> {
    if let Some(level) = opts.opt_level.as_deref() {
        return Ok(level.to_string());
    }
    let (hako, nyash) = crate::config::env::llvm_opt_level_envs();
    match (hako, nyash) {
        (Some(left), Some(right)) if left != right => {
            Err("[freeze:contract][compile-options/opt-level-alias-conflict]".to_string())
        }
        (Some(level), _) | (_, Some(level)) => Ok(level),
        (None, None) => Ok(crate::config::env::DEFAULT_LLVM_OPT_LEVEL.to_string()),
    }
}

pub(super) fn validate_physical_opt_level(level: &str) -> Result<(), String> {
    if level.len() == 1 && matches!(level.as_bytes()[0], b'0'..=b'3') {
        Ok(())
    } else {
        Err("[freeze:contract][compile-options/opt-level] expected 0..3".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::boundary_default_object_opts;

    #[test]
    fn boundary_default_object_opts_is_explicit_boundary() {
        let opts = boundary_default_object_opts(None, None, None, None);
        assert_eq!(opts.compile_recipe.as_deref(), Some("pure-first"));
        assert_eq!(opts.compat_replay.as_deref(), Some("none"));
    }
}
