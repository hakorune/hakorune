use std::path::{Path, PathBuf};

pub struct Opts {
    pub out: Option<PathBuf>,
    pub nyrt: Option<PathBuf>,
    pub opt_level: Option<String>,
    pub timeout_ms: Option<u64>,
    pub compile_recipe: Option<String>,
    pub compat_replay: Option<String>,
}

mod capi_transport;
mod defaults;
mod host_tools;
mod lifecycle_invocation;
mod published_mir_object;
mod runtime_abi_descriptor;
mod runtime_directory;
mod transport_io;
pub use defaults::boundary_default_object_opts;
pub(crate) use host_tools::HostToolsV1;
pub(crate) use runtime_directory::{RuntimeDirectoryV1, LEGACY_RUNTIME_ARCHIVE};

pub(crate) use published_mir_object::{
    dump_published_view_exe_program, emit_portable_string_exe, emit_published_view_exe,
    try_compile_published_view_object,
};
#[cfg(any(test, feature = "llvmlite-compat"))]
pub(crate) use published_mir_object::emit_published_static_method_exe;
#[cfg(any(test, feature = "llvm-boundary"))]
pub(crate) use published_mir_object::try_compile_published_static_method_object;
/// Link a typed published-MIR object with an explicit runtime archive,
/// through the runner's FFI library.
pub(crate) fn link_object_capi_v2(
    obj_in: &Path,
    exe_out: &Path,
    runtime_archive: &Path,
    tools: &HostToolsV1,
    extra_ldflags: Option<&str>,
) -> Result<(), String> {
    capi_transport::link_via_capi_v2(obj_in, exe_out, runtime_archive, tools, extra_ldflags)
}
