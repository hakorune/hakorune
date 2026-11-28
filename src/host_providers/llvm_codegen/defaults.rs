use std::path::PathBuf;

use super::{CodegenRouteRequestV1, Opts};

fn ffi_library_filenames() -> &'static [&'static str] {
    if cfg!(target_os = "windows") {
        &["hako_llvmc_ffi.dll", "libhako_llvmc_ffi.dll"]
    } else if cfg!(target_os = "macos") {
        &[
            "libhako_llvmc_ffi.dylib",
            "hako_llvmc_ffi.dylib",
            "libhako_llvmc_ffi.so",
        ]
    } else {
        &[
            "libhako_llvmc_ffi.so",
            "hako_llvmc_ffi.so",
            "libhako_llvmc_ffi.dylib",
        ]
    }
}

pub(super) fn ffi_library_default_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for name in ffi_library_filenames() {
        out.push(PathBuf::from("target/release").join(name));
        out.push(PathBuf::from("lib").join(name));
    }
    out
}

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
        route_request: CodegenRouteRequestV1::BoundaryPureFirst,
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
    use super::{
        boundary_default_object_opts, ffi_library_default_candidates, ffi_library_filenames,
    };
    use crate::host_providers::llvm_codegen::CodegenRouteRequestV1;
    use std::path::PathBuf;

    #[test]
    fn boundary_default_object_opts_is_explicit_boundary() {
        let opts = boundary_default_object_opts(None, None, None, None);
        assert_eq!(opts.compile_recipe.as_deref(), Some("pure-first"));
        assert_eq!(opts.compat_replay.as_deref(), Some("none"));
        assert_eq!(opts.route_request, CodegenRouteRequestV1::BoundaryPureFirst);
    }

    #[test]
    fn ffi_library_default_candidates_cover_release_and_lib_dirs() {
        let candidates = ffi_library_default_candidates();
        for name in ffi_library_filenames() {
            assert!(candidates.contains(&PathBuf::from("target/release").join(name)));
            assert!(candidates.contains(&PathBuf::from("lib").join(name)));
        }
    }
}
