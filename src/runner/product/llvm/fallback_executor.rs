//! Fallback executor for LLVM mode (mock/legacy)
//!
//! Handles fallback execution when LLVM backends are not available.

use super::error::LlvmRunError;
use nyash_rust::{mir::MirInstruction, mir::MirModule};

/// Fallback executor Box
///
/// **Responsibility**: Execute fallback path (feature check + mock)
/// **Input**: &MirModule
/// **Output**: Result<i32, LlvmRunError> (Ok(exit_code) on success, Err on failure)
pub struct FallbackExecutorBox;

impl FallbackExecutorBox {
    /// Execute fallback path (feature check + mock)
    ///
    /// Fail-fast: if the user explicitly requested the llvmlite harness
    /// but this binary was built without the `llvmlite-compat` feature,
    /// do not silently fall back to mock.
    ///
    /// Otherwise, executes mock execution that inspects the MIR
    /// and returns a deterministic exit code based on Return instructions.
    pub fn execute(
        module: &MirModule,
        policy: &super::LlvmHarnessInvocationPolicyV1,
    ) -> Result<i32, LlvmRunError> {
        crate::mir::backend_capability::enforce_mir_backend_supported(module, "llvm-mock-fallback")
            .map_err(LlvmRunError::fatal)?;

        // Fail-fast: if the user explicitly requested the llvmlite harness
        // but this binary was built without the `llvmlite-compat` feature,
        // do not silently fall back to mock.
        if policy.primary_request_failfast {
            return Err(LlvmRunError::fatal(
                "LLVM harness requested (NYASH_LLVM_USE_HARNESS=1), but this binary was built without `--features llvmlite-compat`.\n\
Fix:\n  cargo build --release -p nyash-rust --features llvm-boundary,llvmlite-compat --bin hakorune\n\
Then ensure prerequisites:\n  cargo build --release -p nyash-llvm-compiler\n  cargo build --release -p nyash_kernel\n\
Tip: tools/run_llvm_harness.sh <program.hako>"
            ));
        }

        hakorune_runtime::console_println!("🔧 Mock LLVM Backend Execution:");
        hakorune_runtime::console_println!("   Build with --features llvm for real backend.");

        // NamingBox SSOT: Select entry (arity-aware, Main.main → main fallback)
        let entry =
            crate::runner::modes::common_util::entry_selection::select_entry_function(module);

        if let Some(main_func) = module.functions.get(&entry) {
            for (_bid, block) in &main_func.blocks {
                if let Some(term) = &block.terminator {
                    match term {
                        MirInstruction::Return { value: Some(_) } => {
                            hakorune_runtime::console_println!("✅ Mock exit code: 42");
                            return Ok(42);
                        }
                        MirInstruction::Return { value: None } => {
                            hakorune_runtime::console_println!("✅ Mock exit code: 0");
                            return Ok(0);
                        }
                        _ => {}
                    }
                }
            }
        }

        hakorune_runtime::console_println!("✅ Mock exit code: 0");
        Ok(0)
    }
}
