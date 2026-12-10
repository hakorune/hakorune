use std::path::{Path, PathBuf};

macro_rules! llvm_emit_error {
    ($($arg:tt)*) => {{
        if crate::config::env::cli_verbose_enabled() {
            crate::runtime::get_global_ring0()
                .log
                .error(&format!($($arg)*));
        }
    }};
}

macro_rules! llvm_emit_debug {
    ($($arg:tt)*) => {{
        crate::runtime::get_global_ring0()
            .log
            .debug(&format!($($arg)*));
    }};
}

pub struct Opts {
    pub out: Option<PathBuf>,
    pub nyrt: Option<PathBuf>,
    pub opt_level: Option<String>,
    pub timeout_ms: Option<u64>,
    pub compile_recipe: Option<String>,
    pub compat_replay: Option<String>,
    pub(crate) route_request: CodegenRouteRequestV1,
}

/// Physical route admission for the MIR(JSON) compatibility port.
/// This is not a semantic receipt; it only identifies the caller's transport
/// policy and keeps ordinary env.codegen calls away from ambient keep lanes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodegenRouteRequestV1 {
    BoundaryPureFirst,
    ExplicitHarnessCompat,
}

impl Opts {
    /// Select the explicit harness compatibility admission from another crate.
    pub fn select_explicit_harness_compat(&mut self) {
        self.route_request = CodegenRouteRequestV1::ExplicitHarnessCompat;
    }
}

mod capi_transport;
mod defaults;
mod lifecycle_invocation;
mod ll_emit_compare_driver;
mod ll_emit_compare_source;
mod ll_tool_driver;
pub mod mir_json_text_object;
mod normalize;
mod provider_keep;
mod published_mir_object;
mod route;
mod runtime_abi_descriptor;
mod transport_io;
mod transport_paths;
pub use defaults::boundary_default_object_opts;

pub(crate) use published_mir_object::{
    dump_published_module_exe_program, dump_published_view_exe_program, emit_portable_string_exe,
    emit_published_static_method_exe, emit_published_view_exe,
    try_compile_published_static_method_object, try_compile_published_view_object,
};
/// Compile textual LLVM IR to an object file through the thin Rust tool boundary.
pub fn ll_text_to_object(ll_text: &str, opts: Opts) -> Result<PathBuf, String> {
    let out_path = transport_paths::resolve_backend_object_output(&opts);
    transport_io::ensure_backend_output_parent(&out_path);
    ll_tool_driver::ll_text_to_object(ll_text, &out_path, "ll-text")?;
    Ok(out_path)
}

/// Link an object to an executable via C-API FFI bundle.
pub fn link_object_capi(
    obj_in: &Path,
    exe_out: &Path,
    extra_ldflags: Option<&str>,
) -> Result<(), String> {
    if crate::config::env::cabi_trace() {
        llvm_emit_debug!("[hb:link:ldflags] {}", extra_ldflags.unwrap_or("<none>"));
    }
    capi_transport::link_via_capi(obj_in, exe_out, extra_ldflags)
}

/// Link a typed published-MIR object with an explicit runtime archive.
pub fn link_object_capi_v2(
    obj_in: &Path,
    exe_out: &Path,
    runtime_archive: &Path,
    extra_ldflags: Option<&str>,
) -> Result<(), String> {
    capi_transport::link_via_capi_v2(obj_in, exe_out, runtime_archive, extra_ldflags)
}

pub fn normalize_mir_json_for_backend(mir_json: &str) -> Result<String, String> {
    normalize::normalize_mir_json_for_backend(mir_json)
}
