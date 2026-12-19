//! Selected Boundary executor.
//!
//! This module owns only the selected Dynamic physical route. The
//! compatibility harness remains in `harness_executor`; both modules share
//! the existing process runner until the feature recut is complete.

use super::error::LlvmRunError;
use nyash_rust::mir::MirModule;

/// Boundary executor for the selected Dynamic artifact lane.
pub struct BoundaryExecutorBox;

impl BoundaryExecutorBox {
    /// Emit, root-validate, launch, and clean one selected artifact bundle.
    ///
    /// The selected route is Boundary-only: failures are terminal and never
    /// fall through to the compatibility harness or mock executor.
    /// `runtime` and `tools` are the runner's one resolution; the selected
    /// lane has no directory or tool of its own. Its child `ny-llvmc` takes
    /// the directory of the legacy archive.
    #[cfg(feature = "llvm-boundary")]
    pub(crate) fn try_execute_selected_dynamic(
        module: &MirModule,
        runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
        tools: &crate::host_providers::llvm_codegen::HostToolsV1,
    ) -> Result<i32, LlvmRunError> {
        let nyrt_dir = runtime
            .directory_with(
                crate::host_providers::llvm_codegen::LEGACY_RUNTIME_ARCHIVE,
                crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1,
            )
            .map_err(|error| {
                LlvmRunError::fatal(format!("selected Dynamic NyRt archive error: {error}"))
            })?;
        let exe_out = "tmp/nyash_llvm_run";
        let bundle = crate::runner::modes::common_util::selected_dynamic_artifact_bundle::
            selected_dynamic_bundle_path(exe_out);
        let fence = crate::runner::modes::common_util::selected_dynamic_artifact_bundle::
            emit_selected_dynamic(
                module,
                bundle.to_string_lossy().as_ref(),
                &nyrt_dir,
                tools,
                None,
            )
            .map_err(|error| {
                LlvmRunError::fatal(format!("selected Dynamic Boundary emit-exe error: {error}"))
            })?;
        fence
            .launch_and_cleanup(|program| {
                run_emitted_executable(program.to_string_lossy().as_ref())
                    .map_err(|error| error.msg)
            })
            .map_err(LlvmRunError::fatal)
    }

    #[cfg(not(feature = "llvm-boundary"))]
    pub(crate) fn try_execute_selected_dynamic(
        _module: &MirModule,
        _runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
        _tools: &crate::host_providers::llvm_codegen::HostToolsV1,
    ) -> Result<i32, LlvmRunError> {
        Err(LlvmRunError::fatal(
            "selected Dynamic Boundary requires the LLVM runner feature",
        ))
    }
}

/// Run an already-published executable and preserve the existing output
/// contract shared by the explicit compatibility lane.
#[cfg(any(feature = "llvm-boundary", feature = "llvmlite-compat"))]
pub(super) fn run_emitted_executable(exe_out: &str) -> Result<i32, LlvmRunError> {
    match crate::runner::modes::common_util::exec::run_executable(exe_out, &[], 20_000) {
        Ok((code, _timed_out, stdout_text)) => {
            if !stdout_text.is_empty() {
                print!("{}", stdout_text);
            }
            hakorune_runtime::console_println!("✅ LLVM (harness) execution completed (exit={})", code);
            Ok(code)
        }
        Err(e) => Err(LlvmRunError::fatal(format!("run executable error: {}", e))),
    }
}
