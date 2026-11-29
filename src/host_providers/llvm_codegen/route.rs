use std::path::PathBuf;

use super::capi_transport::compile_via_capi_keep;
use super::provider_keep::mir_json_to_object_llvmlite;
use super::{CodegenRouteRequestV1, Opts};

pub(super) fn try_compile_via_capi_keep(
    mir_json: &str,
    opts: &Opts,
) -> Result<Option<PathBuf>, String> {
    validate_route_request(opts)?;
    if opts.route_request == CodegenRouteRequestV1::ExplicitHarnessCompat {
        // The named compatibility admission is intentionally a direct
        // harness/provider lane.  Do not let a generic C-ABI probe silently
        // change the meaning of that explicit request.
        return Ok(None);
    }
    if !(crate::config::env::llvm_use_capi() && crate::config::env::extern_provider_c_abi()) {
        return Ok(None);
    }
    match compile_via_capi_keep(mir_json, opts) {
        Ok(out_path) => Ok(Some(out_path)),
        Err(e) => {
            llvm_emit_error!("[llvmemit/capi/failed] {}", e);
            Err(format!("[llvmemit/capi/failed] {}", e))
        }
    }
}

pub(super) fn try_compile_via_explicit_provider_keep(
    mir_json: &str,
    opts: &Opts,
) -> Result<Option<PathBuf>, String> {
    match opts.route_request {
        CodegenRouteRequestV1::ExplicitHarnessCompat => {
            mir_json_to_object_llvmlite(mir_json, opts).map(Some)
        }
        CodegenRouteRequestV1::BoundaryPureFirst => Ok(None),
    }
}

pub(super) fn try_compile_via_boundary_default(
    mir_json: &str,
    opts: &Opts,
) -> Result<Option<PathBuf>, String> {
    validate_route_request(opts)?;
    match compile_via_capi_keep(mir_json, opts) {
        Ok(out_path) => Ok(Some(out_path)),
        Err(error) if capi_boundary_unavailable(&error) => Ok(None),
        Err(error) => {
            llvm_emit_error!("[llvmemit/capi/default-failed] {}", error);
            Err(format!("[llvmemit/capi/default-failed] {}", error))
        }
    }
}

pub(super) fn boundary_default_unavailable_tag() -> String {
    "[llvmemit/capi/default-unavailable] build libhako_llvmc_ffi.so or call the explicit compatibility harness entry".into()
}

fn capi_boundary_unavailable(error: &str) -> bool {
    error.contains("FFI library not found")
        || error.contains("capi not available")
        || error.contains("dlopen failed")
        || error.contains("dlsym failed")
}

fn validate_route_request(opts: &Opts) -> Result<(), String> {
    match opts.route_request {
        CodegenRouteRequestV1::BoundaryPureFirst => {
            if opts.compile_recipe.as_deref() != Some("pure-first") {
                return Err(
                    "[llvmemit/request] Boundary route requires compile_recipe=pure-first"
                        .to_string(),
                );
            }
            if matches!(opts.compat_replay.as_deref(), Some(value) if value != "none") {
                return Err(
                    "[llvmemit/request] Boundary route rejects compat replay inheritance"
                        .to_string(),
                );
            }
            Ok(())
        }
        CodegenRouteRequestV1::ExplicitHarnessCompat => {
            if opts.compile_recipe.as_deref() != Some("pure-first")
                || opts.compat_replay.as_deref() != Some("harness")
            {
                return Err(
                    "[llvmemit/request] explicit harness route requires pure-first/harness"
                        .to_string(),
                );
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{validate_route_request, CodegenRouteRequestV1};
    use crate::host_providers::llvm_codegen::defaults::boundary_default_object_opts;

    #[test]
    fn boundary_request_rejects_inherited_harness_replay() {
        let mut opts = boundary_default_object_opts(None, None, None, None);
        opts.route_request = CodegenRouteRequestV1::BoundaryPureFirst;
        opts.compile_recipe = Some("pure-first".to_string());
        opts.compat_replay = Some("harness".to_string());
        let err = validate_route_request(&opts).expect_err("ambient replay must stop");
        assert!(err.contains("rejects compat replay inheritance"));
    }

    #[test]
    fn explicit_harness_request_requires_exact_recipe_and_replay() {
        let mut opts = boundary_default_object_opts(None, None, None, None);
        opts.route_request = CodegenRouteRequestV1::ExplicitHarnessCompat;
        opts.compile_recipe = Some("pure-first".to_string());
        opts.compat_replay = Some("harness".to_string());
        validate_route_request(&opts).expect("named compat admission should validate");
    }
}
